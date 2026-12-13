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

-- What Rust reads: the chain flattened into steps, each a list of notes.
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

-- what a step holds, as an error names it
local function shown(value)
	local k = kind(value)
	if k then
		return "a synth." .. k
	end
	return "a " .. type(value)
end

local SHAPE = "a step is a note, a chord, synth.rest, or a list of these"

-- Adds the notes `value` starts to `into`. A list nests once, so a step
-- can hold chords, and no deeper.
local function collect(value, into, where, depth)
	local k = kind(value)
	if k == "note" then
		into[#into + 1] = value
	elseif k == "rest" then
		return
	elseif k == nil and type(value) == "table" and depth < 2 then
		for key in pairs(value) do
			if type(key) ~= "number" then
				error(where .. ": " .. SHAPE .. "; got a table with `" .. tostring(key) .. "`", 0)
			end
		end
		for i = 1, #value do
			collect(value[i], into, where, depth + 1)
		end
	else
		error(where .. ": " .. SHAPE .. "; got " .. shown(value), 0)
	end
end

-- `name` is the pattern as an error shows it; `steps` names no step's pattern.
local function resolve(pattern, into, made, name)
	if kind(pattern) ~= nil or type(pattern) ~= "table" then
		error(made .. name .. " is " .. shown(pattern) .. "; a pattern is a list of steps", 0)
	end
	local where = made .. (name == "`steps`" and "" or name .. " ")
	for i = 1, #pattern do
		local notes = {}
		collect(pattern[i], notes, where .. "step " .. i, 0)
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
	instrument = "each note names its instrument: lead:note(60)",
	instruments = "each note names its instrument: lead:note(60)",
	patterns = "`chain` takes the patterns themselves: chain = { riff, riff }",
}

-- `opts` is the stamped table construct built.
-- Every step resolved to the notes it starts, so Rust reads one shape.
new = function(opts)
	for key in pairs(opts) do
		if scene_fields[key] then
			error("sequence: `" .. key .. "` belongs on synth.scene", 2)
		elseif gone[key] then
			error("sequence: no `" .. key .. "`; " .. gone[key], 2)
		elseif not known[key] then
			error("sequence: unknown field '" .. tostring(key) .. "'", 2)
		end
	end
	if opts.steps ~= nil and opts.chain ~= nil then
		error("sequence: give `steps` or `chain`, not both", 2)
	end

	local made = "sequence made at " .. tostring(getmetatable(opts).at) .. ": "
	local steps = {}
	local chain = opts.chain or {}
	if type(chain) ~= "table" then
		error(made .. "`chain` is " .. shown(chain) .. "; it lists patterns", 0)
	end
	if opts.chain ~= nil then
		for _ = 1, opts.loop do
			for i, pattern in ipairs(chain) do
				resolve(pattern, steps, made, "chain[" .. i .. "]")
			end
		end
	else
		resolve(opts.steps or {}, steps, made, "`steps`")
	end

	return {
		division = opts.division,
		steps = steps,
		chain = #chain,
		loop = opts.loop,
	}
end

return sequence
