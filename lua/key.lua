-- A key is a scale placed on a tonic note. It answers the musical
-- questions: which note is degree n, which chord is V, how a note is spelled.

local fail = ...

local construct = require("daw.construct")
local vet = require("daw.vet")

local methods, note_at -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

---@class daw.KeyOpts
---@field scale daw.Scale which tones the music uses
---@field tonic integer the note of degree 1 (MIDI 62 is D4); fixes the register too
---@field spelled? daw.Sharp|daw.Flat how a tonic between letters is written: C♯, not D♭

---@class daw.Key: daw.KeyOpts
---@field chord table<string, daw.Chord> a numeral's triad on this key: `d.chord.V`, `d.chord.ii`; upper case is major, lower minor
local Key = {}

local kind, whole = vet.kind, vet.whole

local fields = { scale = true, tonic = true, spelled = true }

local function make(opts, at)
	local ok = type(opts) == "table"
	local unknown = ok and vet.unknown(opts, fields)
	if unknown then
		fail("key_unknown_field", { field = unknown })
	end
	ok = ok
		and kind(opts.scale) == "scale"
		and whole(opts.tonic)
		and (opts.spelled == nil or kind(opts.spelled) == "sharp" or kind(opts.spelled) == "flat")
	if not ok then
		fail("key_shape")
	end
	local made = construct("key", at, opts, {})
	getmetatable(made).__index = function(self, name)
		-- `d.chord.V`: numerals on this key
		if name == "chord" then
			return getmetatable(require("daw.chord")).on(self)
		end
		return methods[name]
	end
	-- for a chord's root, unchecked; on the key, as daw.chord cannot
	-- require daw.key, which requires it
	getmetatable(made).note_at = note_at
	return made
end

-- `scale:on(tonic, opts)`
local function on(scale, tonic, opts, at)
	local given, unknown = vet.options(opts, { spelled = true })
	if unknown then
		fail("key_unknown_field", { field = unknown })
	end
	return make({ scale = scale, tonic = tonic, spelled = given.spelled }, at)
end

---@class daw.key
---@overload fun(opts: daw.KeyOpts): daw.Key
local key = setmetatable({}, {
	__call = function(_, opts)
		return make(opts, site())
	end,
	-- for `scale:on`, which names its own caller's line
	on = on,
})

local function check(self)
	if kind(self) ~= "key" then
		fail("key_with_dot")
	end
end

-- The same scale on a tonic `tones` higher (negative is lower): a new key.
---@param tones integer tones of the system; one is a semitone in 12-tone
---@return daw.Key
function Key:transpose(tones)
	check(self)
	if not whole(tones) then
		fail("transpose_not_whole")
	end
	return make({ scale = self.scale, tonic = self.tonic + tones, spelled = self.spelled }, site())
end

-- The note of degree `n`, any whole number: 0 is the degree below the tonic.
function note_at(self, n)
	return self.tonic + getmetatable(self.scale).tone_at(self.scale, n)
end

-- The note at scale degree `n` of this key, counted from the tonic as 1,
-- as a one-tone chord. Past the scale's last degree it climbs an octave:
-- in a 7-note scale, 8 is the tonic an octave up and 9 the 2nd, as
-- extensions are named.
---@param n integer scale degree based on this key, from 1
---@return daw.Chord # `.notes[1]` is the note number
function Key:degree(n)
	check(self)
	if not whole(n) or n < 1 then
		fail("degree_out_of_range")
	end
	return getmetatable(require("daw.chord")).bound({ note_at(self, n) }, self, site())
end

-- The degree `tone` is in the key's scale, or nil if it's not there.
local function degree_of(self, tone)
	for i, t in ipairs(self.scale.tones) do
		if t == tone then
			return i
		end
	end
	return nil
end

local function note_of(self, note)
	check(self)
	if not whole(note) then
		fail("not_a_note")
	end
end

-- How `note` is numbered on a chord chart in this key: its scale degree,
-- with the accidental that reaches it (the alphabet rule).
---@param note integer
---@return string # "3" for F♯ in D major; "♯4" for F♯ in C lydian
function Key:spell(note)
	note_of(self, note)
	local system = self.scale.system
	local tone = (note - self.tonic) % system.tones -- tones above the tonic: 66 - 62 = 4

	return system.spell(degree_of(self, tone), tone) -- "3"
end

-- The letters in order, each with the tone it sits on: C on 0, D on 2.
local function lettered(system)
	local out = {}
	for i, letter in ipairs(system.letters) do
		if letter ~= "" then
			out[#out + 1] = { letter = letter, tone = i - 1 }
		end
	end
	return out
end

-- How far `tone` is from `from` the short way round: C to B is -1, B to C is +1.
local function nearest(tone, from, period)
	local d = (tone - from) % period
	if d > period / 2 then
		d = d - period
	end
	return d
end

-- Ionian, the major scale, is every degree a chart writes as a bare
-- number: "3" is 4 tones up, where "♭3" is 3.
local function ionian(system)
	local out = {}
	for degree = 1, #lettered(system) do
		for tone = 0, system.tones - 1 do
			if system.spell(degree, tone) == tostring(degree) then
				out[degree] = tone
			end
		end
	end
	return out
end

-- A tonic's major scale, spelled: a letter per degree in a row from the
-- tonic's letter, each moved by the accidental that puts it on ionian's
-- tone for that degree. From D: D E F♯ G A B C♯, since ionian's 3rd is 4
-- tones up and F is only 3.
local function major(system, ion, tonic, first)
	local letters = lettered(system)
	local out = {}
	for degree, tone in ipairs(ion) do
		local at = letters[(first + degree - 2) % #letters + 1]
		out[degree] = { letter = at.letter, offset = nearest(tonic + tone, at.tone, system.tones) }
	end
	return out
end

-- Where a chart spelling puts `tone`, `degree` of a scale: the index of
-- its number in the major scale, and how far the tone is from ionian's
-- tone there. ♯4 is 6 tones up where 4 is 5: index 4, +1.
local function charted(system, ion, degree, tone)
	local number = tonumber(system.spell(degree, tone):match("%d+$"))
	local index = (number - 1) % #ion + 1
	return index, nearest(tone, ion[index], system.tones)
end

-- What naming a key's notes needs, worked out once: ionian, and the
-- tonic's major scale on the letter whose spelling of the key's own
-- degrees has fewer accidentals. 61 minor is C♯ (4 sharps), not D♭
-- (8 flats, as B𝄫 counts two). A tie goes to the sharp, as F♯ major
-- over G♭. `spelled` keeps only sharp or only flat letters.
local function naming(self)
	local system = self.scale.system
	local ion = ionian(system)
	local spelled = kind(self.spelled)
	local sign = spelled and system.accidentals[spelled].offset
	local best, cost, lead
	for i, at in ipairs(lettered(system)) do
		local offset = nearest(self.tonic, at.tone, system.tones)
		if sign == nil or offset * sign >= 0 then
			local scale = major(system, ion, self.tonic, i)
			local sum = 0
			for degree, tone in ipairs(self.scale.tones) do
				local index, moved = charted(system, ion, degree, tone)
				sum = sum + math.abs(moved + scale[index].offset)
			end
			if best == nil or sum < cost or (sum == cost and offset > lead) then
				best, cost, lead = scale, sum, offset
			end
		end
	end
	return { ionian = ion, scale = best }
end

-- The marks that move a letter by `offset`: 1 is "♯", -2 is "𝄫", and
-- past the largest mark they repeat.
local function marks(accidentals, offset)
	local out = ""
	while offset ~= 0 do
		local mark
		for _, a in pairs(accidentals) do
			local fits = a.offset * offset > 0 and math.abs(a.offset) <= math.abs(offset)
			if fits and (mark == nil or math.abs(a.offset) > math.abs(mark.offset)) then
				mark = a
			end
		end
		out = out .. mark.char
		offset = offset - mark.offset
	end
	return out
end

-- `note` named by `named`, from naming(self).
local function name_in(self, named, note)
	local system = self.scale.system
	local tone = (note - self.tonic) % system.tones
	local index, offset = charted(system, named.ionian, degree_of(self, tone), tone)

	local letter = named.scale[index] -- 4th of C: F
	offset = offset + letter.offset -- F, raised: F♯

	-- MIDI counts octaves from C-1; the letter keeps its own, so C♭4 sits below C4
	local octave = math.floor((note - offset) / system.tones) - 1
	return letter.letter .. marks(system.accidentals, offset), octave
end

-- How `note` is named in this key: its chart number read off the
-- tonic's major scale, so the letter follows the alphabet rule.
-- The tonic is spelled with fewer accidentals over the key's own
-- degrees (61 minor is C♯; F♯ major wins the 6-6 tie with G♭),
-- unless the key says `spelled`.
---@param note integer
---@return string name "F♯" in D major, "G♭" in D♭ major
---@return integer octave the letter's own: C♭4 is 59, B♯3 is 60
function Key:name(note)
	note_of(self, note)
	return name_in(self, naming(self), note)
end

-- Every MIDI note's name with its octave, as `:name` gives them, the
-- key's spelling worked out once: `[61]` is "C4", note 60. Second, the
-- same names without their octave: `[61]` is "C". Third, each note's
-- scale degree as `:spell` gives it: "3", or "♭3" off the scale.
---@return string[] names
---@return string[] letters
---@return string[] degrees
function Key:names()
	check(self)
	local named = naming(self)
	local out, letters, degrees = {}, {}, {}
	for note = 0, 127 do
		local letter, octave = name_in(self, named, note)
		out[note + 1] = letter .. octave
		letters[note + 1] = letter
		degrees[note + 1] = self:spell(note)
	end
	return out, letters, degrees
end

methods = Key

return key
