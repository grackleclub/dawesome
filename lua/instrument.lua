local osc = require("synth.osc")
local envelope = require("synth.envelope")
local construct = require("synth.construct")

local defaults, note_defaults, methods -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("synth.site")

---@class synth.instrument
---@overload fun(opts?: synth.InstrumentOpts): synth.Instrument
local instrument = setmetatable({}, {
	__call = function(_, opts)
		local made = construct("instrument", site(), opts, defaults)
		if made.oscillator == nil then
			made.oscillator = osc()
		end
		if made.envelope == nil then
			made.envelope = envelope()
		end
		getmetatable(made).__index = methods
		return made
	end,
})

---@class synth.InstrumentOpts
---@field name? string shown in reports; nothing looks an instrument up by it
---@field oscillator? synth.Osc
---@field envelope? synth.Envelope
---@field voice_count? integer notes it can sound at once; 1 is mono

-- Each call to synth.instrument is a new instrument with its own voices,
-- baked once however many notes it plays.
---@class synth.Instrument: synth.InstrumentOpts
local Instrument = {}

---@class synth.NoteOpts
---@field duration? number steps to sound; may exceed 1
---@field velocity? integer 1 to 127

---@class synth.Note
---@field instrument synth.Instrument
---@field note integer MIDI note, 0 to 127
---@field duration number
---@field velocity integer

-- oscillator and envelope: synth.osc() and synth.envelope() when none is given
defaults = {
	-- notes this instrument can sound at once; 1 is mono
	voice_count = 32,
}

note_defaults = {
	duration = 0.5, -- steps to sound; may exceed 1
	velocity = 127, -- 1 to 127
}

-- `at` is read by the public method, so a chord's notes share its line.
local function play(self, n, opts, at)
	local meta = getmetatable(self)
	if type(meta) ~= "table" or meta.kind ~= "instrument" then
		error("call it on an instrument with a colon: lead:note(60)", 3)
	end
	if opts ~= nil and type(opts) ~= "table" then
		error("a note's options are a table: { duration = 1, velocity = 100 }", 3)
	end
	local fields = {}
	for key, value in pairs(opts or {}) do
		fields[key] = value
	end
	if fields.note ~= nil or fields.instrument ~= nil then
		error("a note's options take `duration` and `velocity`", 3)
	end
	fields.note = n
	fields.instrument = self
	return construct("note", at, fields, note_defaults)
end

-- One note played by this instrument.
---@param n integer MIDI note, 0 to 127
---@param opts? synth.NoteOpts
---@return synth.Note
function Instrument:note(n, opts)
	-- not a tail call, which would drop this frame and misplace play's error
	local made = play(self, n, opts, site())
	return made
end

-- A chord: every note at once, with the same options.
---@param ns integer[] MIDI notes, 0 to 127
---@param opts? synth.NoteOpts
---@return synth.Note[]
function Instrument:notes(ns, opts)
	local at = site()
	if type(ns) ~= "table" then
		error("notes takes a list of MIDI notes: lead:notes({ 60, 64, 67 })", 2)
	end
	local out = {}
	for i, n in ipairs(ns) do
		out[i] = play(self, n, opts, at)
	end
	return out
end

methods = Instrument

return instrument
