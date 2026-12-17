local fail = ...

local construct = require("synth.construct")

local new, defaults -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("synth.site")

---@class synth.sequence
---@overload fun(opts: synth.SequenceOpts): synth.Sequence
local sequence = setmetatable({}, {
	__call = function(_, opts)
		local filled = construct("sequence", site(), opts, defaults)
		-- the flattened result is a new table, so it takes the stamp over
		return setmetatable(new(filled), getmetatable(filled))
	end,
})

-- A note, a chord, `synth.rest`, or a list of these played together.
---@alias synth.Step synth.Note | synth.Note[] | synth.Rest | (synth.Note | synth.Note[] | synth.Rest)[]

-- Either a flat `steps` list, or patterns arranged by `chain`.
---@class synth.SequenceOpts
---@field division? number steps per beat; 4 = sixteenths
---@field steps? synth.Step[]
---@field chain? synth.Step[][] patterns, in play order
---@field loop? integer times to play the chain

-- Read by Rust: the chain flattened into steps, each a list of notes.
---@class synth.Sequence
---@field division number
---@field steps synth.Note[][]
---@field chain integer how many patterns the chain held
---@field loop integer

defaults = {
	division = 1, -- steps per beat; 4 = sixteenths
	loop = 1, -- times to play the chain
}

local function kind(value)
	local meta = type(value) == "table" and getmetatable(value)
	return type(meta) == "table" and meta.kind or nil
end

-- a step's value, as an error names it
local function shown(value)
	local k = kind(value)
	if k then
		return "synth." .. k
	end
	return type(value)
end

-- Adds the notes `value` starts to `into`. A list nests once, so a step
-- can hold chords, and no deeper. `where` places the step for a fault.
local function collect(value, into, where, depth)
	local k = kind(value)
	if k == "note" then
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
}

-- fields a sequence once held, now the whole scene's
local scene_fields = {
	bpm = true,
	input = true,
	tuning = true,
	filter = true,
}

-- fields a sequence once held, now said by the notes themselves
local gone = {
	instrument = true,
	instruments = true,
	patterns = true,
}

-- `opts` is the stamped table construct built.
-- Every step resolved to the notes it starts, so Rust reads one shape.
new = function(opts)
	for key in pairs(opts) do
		if scene_fields[key] then
			fail("sequence_scene_field", { field = key })
		elseif gone[key] then
			fail("sequence_field_gone", { field = key })
		elseif not known[key] then
			fail("sequence_unknown_field", { field = tostring(key) })
		end
	end
	if opts.steps ~= nil and opts.chain ~= nil then
		fail("sequence_steps_and_chain")
	end

	local at = tostring(getmetatable(opts).at)
	local steps = {}
	local chain = opts.chain or {}
	if type(chain) ~= "table" then
		fail("chain_not_a_list", { at = at, got = shown(chain) })
	end
	if opts.chain ~= nil then
		for _ = 1, opts.loop do
			for i, pattern in ipairs(chain) do
				resolve(pattern, steps, at, i)
			end
		end
	else
		resolve(opts.steps or {}, steps, at, nil)
	end

	return {
		division = opts.division,
		steps = steps,
		chain = #chain,
		loop = opts.loop,
	}
end

return sequence
