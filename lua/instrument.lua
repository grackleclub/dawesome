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
		if made.transposition == nil then
			made.transposition = 0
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
---@field transposition? integer tones it sounds above what is written; see `:transpose`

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
---@field root? integer the tonic of the key it was played in; a tuning with no root counts from it

-- A chord's notes waiting for the key of the sequence that plays them.
---@class daw.Pending
---@field instrument daw.Instrument
---@field chord daw.UnboundChord
---@field shift integer tones a transposed sequence moved it
---@field duration number
---@field velocity integer

-- oscillator: daw.osc() when none is given; envelope: envelope/gate.lua

local function kind(value)
	local meta = type(value) == "table" and getmetatable(value)
	return type(meta) == "table" and meta.kind or nil
end

-- `at` is read by the public method, so a chord's notes share its line.
local function play(self, n, opts, at)
	if kind(self) ~= "instrument" then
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
	fields.instrument = self
	if kind(n) == "unbound" then
		fields.chord = n
		fields.shift = 0
		return construct("pending", at, fields, require("daw.defaults").note)
	end
	if kind(n) == "chord" then
		local out = {}
		for i, note in ipairs(n.notes) do
			out[i] = play(self, note, opts, at)
			out[i].root = n.key.tonic
		end
		return out
	end
	fields.note = n
	return construct("note", at, fields, require("daw.defaults").note)
end

-- A note played by this instrument, or a chord's notes together.
-- A chord from a key (`d.chord.V`, `d:degree(3)`) plays now; one from
-- `daw.chord` or `daw.degree` plays in the key of its sequence.
---@param n integer|daw.Chord|daw.UnboundChord MIDI note, 0 to 127, or a chord
---@param opts? daw.NoteOpts
---@return daw.Note|daw.Note[]|daw.Pending
function Instrument:note(n, opts)
	return play(self, n, opts, site())
end

-- The same sound, sounding `tones` above what is written (negative is
-- below): a B♭ clarinet is `transpose(-2)`. Sequences and inputs speak in
-- written notes; a tuning's root moves with the sound. A new instrument,
-- with its own voices.
---@param tones integer
---@return daw.Instrument
function Instrument:transpose(tones)
	if kind(self) ~= "instrument" then
		fail("instrument_with_dot")
	end
	if type(tones) ~= "number" or tones ~= math.floor(tones) then
		fail("transpose_not_whole")
	end
	local fields = {}
	for key, value in pairs(self) do
		fields[key] = value
	end
	fields.transposition = self.transposition + tones
	local made = construct("instrument", site(), fields, {})
	getmetatable(made).__index = methods
	return made
end

-- for a sequence binding its pending chords: their notes, placed where
-- the chord was written
getmetatable(instrument).play = play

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
