local fail = ...

local osc = require("daw.osc")
local construct = require("daw.construct")

local methods -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")
-- requires a stock module, or its built-in copy when missing
local stock = require("daw.stock")

---@class daw.instrument
---@overload fun(opts?: daw.InstrumentOpts): daw.Instrument
local instrument = setmetatable({}, {
	__call = function(_, opts)
		local defaults = require("daw.defaults").instrument
		local with = defaults
		if opts == nil or opts.envelope == nil then
			-- copied by construct, as every default is
			with = { envelope = stock("envelope.gate", "the default envelope for an instrument with no envelope") }
			for key, value in pairs(defaults) do
				with[key] = value
			end
		end
		local made = construct("instrument", site(), opts, with)
		if made.oscillator == nil then
			made.oscillator = osc()
		end
		getmetatable(made).__index = methods
		return made
	end,
})

---@class daw.InstrumentOpts
---@field name? string shown in reports; nothing looks an instrument up by it
---@field oscillator? daw.Osc
---@field envelope? daw.Envelope
---@field voice_count? integer notes it can sound at once; 1 is mono

-- Each call to daw.instrument is a new instrument with its own voices,
-- baked once however many notes it plays.
---@class daw.Instrument: daw.InstrumentOpts
local Instrument = {}

---@class daw.NoteOpts
---@field duration? number steps to sound; may exceed 1
---@field velocity? integer 1 to 127

---@class daw.Note
---@field instrument daw.Instrument
---@field note integer MIDI note, 0 to 127
---@field duration number
---@field velocity integer

-- oscillator: daw.osc() when none is given; envelope: envelope/gate.lua

-- `at` is read by the public method, so a chord's notes share its line.
local function play(self, n, opts, at)
	local meta = getmetatable(self)
	if type(meta) ~= "table" or meta.kind ~= "instrument" then
		fail("note_with_dot")
	end
	if opts ~= nil and type(opts) ~= "table" then
		fail("note_options_not_a_table")
	end
	local fields = {}
	for key, value in pairs(opts or {}) do
		fields[key] = value
	end
	if fields.note ~= nil or fields.instrument ~= nil then
		fail("note_option_field")
	end
	fields.note = n
	fields.instrument = self
	return construct("note", at, fields, require("daw.defaults").note)
end

-- One note played by this instrument.
---@param n integer MIDI note, 0 to 127
---@param opts? daw.NoteOpts
---@return daw.Note
function Instrument:note(n, opts)
	return play(self, n, opts, site())
end

-- A chord: every note at once, with the same options.
---@param ns integer[] MIDI notes, 0 to 127
---@param opts? daw.NoteOpts
---@return daw.Note[]
function Instrument:notes(ns, opts)
	local at = site()
	if type(ns) ~= "table" then
		fail("notes_not_a_list")
	end
	local out = {}
	for i, n in ipairs(ns) do
		out[i] = play(self, n, opts, at)
	end
	return out
end

methods = Instrument

return instrument
