-- A key is a scale placed on a tonic note. It answers the musical
-- questions: which note is degree n, which chord is V, how a note is spelled.

local fail = ...

local construct = require("daw.construct")

local methods -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

---@class daw.KeyOpts
---@field scale daw.Scale which tones the music uses
---@field tonic integer the note of degree 1 (MIDI 62 is D4); fixes the register too
---@field spelled? daw.Sharp|daw.Flat how a tonic between letters is written: C♯, not D♭

---@class daw.Key: daw.KeyOpts
local Key = {}

local function kind(value)
	local meta = type(value) == "table" and getmetatable(value)
	return type(meta) == "table" and meta.kind or nil
end

local function whole(value)
	return type(value) == "number" and value == math.floor(value)
end

local function unknown(opts, allowed)
	for field in pairs(opts) do
		if not allowed[field] then
			fail("key_unknown_field", { field = tostring(field) })
		end
	end
end

local fields = { scale = true, tonic = true, spelled = true }

local function make(opts, at)
	local ok = type(opts) == "table"
	if ok then
		unknown(opts, fields)
	end
	ok = ok
		and kind(opts.scale) == "scale"
		and whole(opts.tonic)
		and (opts.spelled == nil or kind(opts.spelled) == "sharp" or kind(opts.spelled) == "flat")
	if not ok then
		fail("key_shape")
	end
	local made = construct("key", at, opts, {})
	getmetatable(made).__index = methods
	return made
end

-- `scale:on(tonic, opts)`; options are a plain table, anything else is
-- named as its kind
local function on(scale, tonic, opts, at)
	opts = opts or {}
	local given = type(opts) == "table" and kind(opts) == nil and opts or { [kind(opts) or type(opts)] = true }
	unknown(given, { spelled = true })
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

-- The note at scale degree `n` of this key, counted from the tonic as 1.
-- Past the scale's last degree it climbs an octave: in a 7-note scale,
-- 8 is the tonic an octave up and 9 the 2nd, as extensions are named.
---@param n integer scale degree based on this key, from 1
---@return integer # a note number
function Key:degree(n)
	check(self)
	if not whole(n) or n < 1 then
		fail("degree_out_of_range")
	end
	local tones = self.scale.tones
	local octaves = math.floor((n - 1) / #tones)
	return self.tonic + octaves * self.scale.system.tones + tones[(n - 1) % #tones + 1]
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

	-- the degree this tone is in the scale, if it's there
	local degree = nil
	for i, t in ipairs(self.scale.tones) do
		if t == tone then
			degree = i
		end
	end

	return system.spell(degree, tone) -- "3"; no degree: the default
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
local function ionian(system, count)
	local out = {}
	for degree = 1, count do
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
local function major(system, tonic, first)
	local letters = lettered(system)
	local out = {}
	for degree, tone in ipairs(ionian(system, #letters)) do
		local at = letters[(first + degree - 2) % #letters + 1]
		out[degree] = { letter = at.letter, offset = nearest(tonic + tone, at.tone, system.tones) }
	end
	return out
end

-- The tonic's letter is the one whose major scale has fewer accidentals:
-- 61 is D♭ (5 flats), not C♯ (7 sharps). F♯ and G♭ both have 6; the sharp
-- wins a tie. `spelled` keeps only sharp or only flat letters.
local function tonic_scale(self)
	local system = self.scale.system
	local sign = ({ sharp = 1, flat = -1 })[kind(self.spelled)]
	local best, cost, lead
	for i, at in ipairs(lettered(system)) do
		local offset = nearest(self.tonic, at.tone, system.tones)
		if sign == nil or offset * sign >= 0 then
			local scale = major(system, self.tonic, i)
			local sum = 0
			for _, letter in ipairs(scale) do
				sum = sum + math.abs(letter.offset)
			end
			if best == nil or sum < cost or (sum == cost and offset > lead) then
				best, cost, lead = scale, sum, offset
			end
		end
	end
	return best
end

-- The marks that move a letter by `offset`: 1 is "♯", -2 is "𝄫", and
-- past the largest mark they repeat.
local function marks(accidentals, offset)
	local out = ""
	while offset ~= 0 do
		local mark
		for _, a in ipairs(accidentals) do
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

-- How `note` is named in this key: its chart number read off the
-- tonic's major scale, so the letter follows the alphabet rule.
-- The tonic is spelled with fewer accidentals (61 is D♭: 5 flats beat
-- C♯'s 7 sharps; F♯ wins the 6-6 tie), unless the key says `spelled`.
---@param note integer
---@return string name "F♯" in D major, "G♭" in D♭ major
---@return integer octave the letter's own: C♭4 is 59, B♯3 is 60
function Key:name(note)
	note_of(self, note)
	local system = self.scale.system
	local spelling = self:spell(note) -- "♯4"
	local number = spelling:match("%d+$")
	local rest = spelling:sub(1, #spelling - #number) -- "♯"

	-- each mark the spelling starts with moves the letter: ♯ is +1
	local offset = 0
	while rest ~= "" do
		local found
		for _, a in ipairs(system.accidentals) do
			if rest:sub(1, #a.char) == a.char then
				found = a
			end
		end
		if found == nil then
			fail("spelling_mark", { spelling = spelling })
		end
		offset = offset + found.offset
		rest = rest:sub(#found.char + 1)
	end

	local scale = tonic_scale(self)
	local letter = scale[(tonumber(number) - 1) % #scale + 1] -- 4th of C: F
	offset = offset + letter.offset -- F, raised: F♯

	-- MIDI counts octaves from C-1; the letter keeps its own, so C♭4 sits below C4
	local octave = math.floor((note - offset) / system.tones) - 1
	return letter.letter .. marks(system.accidentals, offset), octave
end

methods = Key

return key
