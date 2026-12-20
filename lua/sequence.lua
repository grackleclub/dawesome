local fail = ...

local construct = require("daw.construct")

local new -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

---@class daw.sequence
---@overload fun(opts: daw.SequenceOpts): daw.Sequence
local sequence = setmetatable({}, {
	__call = function(_, opts)
		local filled = construct("sequence", site(), opts, require("daw.defaults").sequence)
		return new(filled, 0, getmetatable(filled))
	end,
})

-- A note, a chord, `daw.rest`, or a list of these played together.
---@alias daw.Step daw.Note | daw.Note[] | daw.Pending | daw.Rest | (daw.Note | daw.Note[] | daw.Pending | daw.Rest)[]

-- Either a flat `steps` list, or patterns and sequences arranged by `chain`.
---@class daw.SequenceOpts
---@field division? number steps per beat; 4 = sixteenths
---@field steps? daw.Step[]
---@field chain? (daw.Step[]|daw.Sequence)[] patterns or sequences, in play order; a sequence in a chain keeps its own division
---@field loop? integer times to play the chain
---@field key? daw.Key plays `daw.chord` and `daw.degree` steps, and roots each note's tuning; none: that of the sequence whose chain holds it, else the scene's

-- Read by Rust: the chain flattened into steps, each a list of notes.
---@class daw.Sequence
---@field division number
---@field steps daw.Note[][]
---@field divisions number[] each step's division: a sequence in a chain keeps its own
---@field chain integer how many patterns the chain held
---@field loop integer
local Sequence = {}

local shape = require("daw.shape")
local kind = shape.kind

-- a step's value, as an error names it
local function shown(value)
	local k = kind(value)
	if k then
		return "daw." .. k
	end
	return type(value)
end

-- Adds the notes `value` starts to `into`. A list nests once, so a step
-- can hold chords, and no deeper. `where` places the step for a fault.
local function collect(value, into, where, depth)
	local k = kind(value)
	if k == "note" or k == "pending" then
		into[#into + 1] = value
	elseif k == "rest" then
		return
	elseif k == nil and type(value) == "table" and depth < 2 then
		for key in pairs(value) do
			if type(key) ~= "number" then
				fail("step_key", { at = where.at, chain = where.chain, step = where.step, key = tostring(key) })
			end
		end
		for i = 1, #value do
			collect(value[i], into, where, depth + 1)
		end
	else
		fail("step_not_a_step", { at = where.at, chain = where.chain, step = where.step, got = shown(value) })
	end
end

-- `at` is where the sequence was made; `chain` is the pattern's place in
-- the chain, nil for `steps`.
local function resolve(pattern, into, at, chain)
	if kind(pattern) ~= nil or type(pattern) ~= "table" then
		fail("pattern_not_a_list", { at = at, chain = chain, got = shown(pattern) })
	end
	for i = 1, #pattern do
		local notes = {}
		collect(pattern[i], notes, { at = at, chain = chain, step = i }, 0)
		into[#into + 1] = notes
	end
end

-- A table constructor cannot hold statements, so this makes a function body
-- an expression, letting a loop build a list inline where it is used.
---@generic T
---@param build fun(add: fun(...: T))
---@return T[]
function sequence.list(build)
	local out = {}
	build(function(...)
		for i = 1, select("#", ...) do
			out[#out + 1] = select(i, ...)
		end
	end)
	return out
end

-- The other constructors copy every field they are given, so an unknown
-- one reaches Rust and gets named there. sequence builds its result from
-- scratch and would drop an unknown field, so it checks them here.
local known = {
	division = true,
	chain = true,
	loop = true,
	steps = true,
	key = true,
}

local function copy(value, changes)
	local out = {}
	for field, inner in pairs(value) do
		out[field] = inner
	end
	for field, inner in pairs(changes) do
		out[field] = inner
	end
	return setmetatable(out, getmetatable(value))
end

-- The notes `item` plays in `key`: a note keeps its own root if a chord
-- gave it one; a pending chord becomes notes, moved by its shift.
local function bind(item, key, into)
	if kind(item) == "pending" then
		local moved = item.shift == 0 and key or key:transpose(item.shift)
		local chord = item.chord:resolve(moved)
		local opts = { duration = item.duration, velocity = item.velocity }
		local notes = getmetatable(require("daw.instrument")).play(item.instrument, chord, opts, getmetatable(item).at)
		for _, note in ipairs(notes) do
			into[#into + 1] = note
		end
	elseif item.root == nil then
		into[#into + 1] = copy(item, { root = key.tonic })
	else
		into[#into + 1] = item
	end
end

-- `steps` played in `key`. With no key they stay as they are, and a
-- pending chord fails, named by `at`, the sequence that holds it.
local function bind_steps(steps, key, at)
	if key == nil then
		for _, step in ipairs(steps) do
			for _, item in ipairs(step) do
				if kind(item) == "pending" then
					fail("pending_without_key", { at = at })
				end
			end
		end
		return steps
	end
	local out = {}
	for s, step in ipairs(steps) do
		out[s] = {}
		for _, item in ipairs(step) do
			bind(item, key, out[s])
		end
	end
	return out
end

-- Moves the pending chords of `steps` from `first` on by `shift`.
local function shifted(steps, first, shift)
	if shift == 0 then
		return
	end
	for s = first, #steps do
		for n, item in ipairs(steps[s]) do
			if kind(item) == "pending" then
				steps[s][n] = copy(item, { shift = item.shift + shift })
			end
		end
	end
end

-- `source` is what the sequence was given; `shift` the tones a
-- transpose moved it. Returns its steps, each a list of notes and
-- pending chords, and each step's division: a sequence in a chain keeps
-- its own. One with a key moves its key; one without moves its pending
-- chords, for the key around it to play.
local function flatten(source, shift)
	local at = tostring(getmetatable(source).at)
	local key = source.key
	if key ~= nil and kind(key) ~= "key" then
		fail("sequence_key", { at = at, got = shown(key) })
	end
	if key ~= nil and shift ~= 0 then
		key = key:transpose(shift)
	end

	local steps, divisions = {}, {}
	local chain = source.chain or {}
	if type(chain) ~= "table" then
		fail("chain_not_a_list", { at = at, got = shown(chain) })
	end
	if source.chain ~= nil then
		for _ = 1, source.loop do
			for i, pattern in ipairs(chain) do
				local meta = kind(pattern) == "sequence" and getmetatable(pattern)
				if meta then
					-- a keyless inner plays in this key, which the shift
					-- already moved; moving its steps too would count it twice
					local forward = (key == nil or meta.source.key ~= nil) and shift or 0
					local inner, each = flatten(meta.source, meta.shift + forward)
					for s, step in ipairs(inner) do
						steps[#steps + 1] = step
						divisions[#steps] = each[s]
					end
				else
					local first = #steps + 1
					resolve(pattern, steps, at, i)
					if key == nil then
						shifted(steps, first, shift)
					end
				end
			end
		end
	else
		resolve(source.steps or {}, steps, at, nil)
		if key == nil then
			shifted(steps, 1, shift)
		end
	end

	for s = 1, #steps do
		divisions[s] = divisions[s] or source.division
	end

	if key == nil then
		return steps, divisions
	end
	return bind_steps(steps, key, at), divisions
end

-- `opts` is the stamped table construct built, and `meta` the stamp the
-- result takes.
-- Every step resolved to the notes it starts, so Rust reads one shape.
new = function(opts, shift, meta)
	for key in pairs(opts) do
		if not known[key] then
			fail("sequence_unknown_field", { field = tostring(key) })
		end
	end
	if opts.steps ~= nil and opts.chain ~= nil then
		fail("sequence_steps_and_chain")
	end
	meta.source = opts
	meta.shift = shift
	meta.__index = Sequence
	local steps, divisions = flatten(opts, shift)
	return setmetatable({
		division = opts.division,
		steps = steps,
		divisions = divisions,
		chain = type(opts.chain) == "table" and #opts.chain or 0,
		loop = opts.loop,
	}, meta)
end

local function stamp(value)
	local meta = getmetatable(value)
	if type(meta) ~= "table" or meta.kind ~= "sequence" then
		fail("sequence_with_dot")
	end
	return meta
end

-- The same sequence `tones` higher (negative is lower): its key and every
-- `daw.chord` or `daw.degree` step move; notes and chords from a key do not.
---@param tones integer
---@return daw.Sequence
function Sequence:transpose(tones)
	local meta = stamp(self)
	if not shape.whole(tones) then
		fail("transpose_not_whole")
	end
	return new(meta.source, meta.shift + tones, { kind = "sequence", at = site() })
end

-- With the scene's `key`, every pending chord played and every note
-- rooted; with none, the sequence as it is, failing on a pending chord.
getmetatable(sequence).bind = function(value, key)
	local steps = bind_steps(value.steps, key, tostring(getmetatable(value).at))
	if steps == value.steps then
		return value
	end
	return copy(value, { steps = steps })
end

return sequence
