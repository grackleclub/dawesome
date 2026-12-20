-- The 12-tone system: how many tones an octave has, and how musicians
-- name them. No pitches here: a temperament says what each tone sounds like.

-- The major scale: the tones above C where the natural letters
-- C D E F G A B sit.
local major = { 0, 2, 4, 5, 7, 9, 11 }
local naturals = { "C", "D", "E", "F", "G", "A", "B" }

-- The letter on each tone from C, as MIDI counts; "" is a tone
-- between letters, spelled from a neighbour with an accidental.
local letters = { "", "", "", "", "", "", "", "", "", "", "", "" }
for i, tone in ipairs(major) do
	letters[tone + 1] = naturals[i]
end

-- How a spelling moves a letter: "♭5" is said "flat five".
-- `ascii` is the same mark where Lua names can't hold the symbol: Eb4.
local accidentals = {
	sharp = { offset = 1, char = "♯", ascii = "s" },
	double_sharp = { offset = 2, char = "𝄪", ascii = "ss" },
	flat = { offset = -1, char = "♭", ascii = "b" },
	double_flat = { offset = -2, char = "𝄫", ascii = "bb" },
}

-- Each tone above a root, the octave last. `name` is spoken, read off
-- the major scale: 1, 4, 5 are perfect; 2, 3, 6, 7 major, and one tone
-- lower minor. `degrees` are the chart spellings of the tone, all
-- enharmonic: a scale picks the one numbered for where the tone falls
-- in it (the alphabet rule: lydian's 4th degree is "♯4", locrian's 5th
-- is "♭5"), and the first is shown when no scale decides.
-- `extension` is its name an octave up, the degree plus 7: 9, 11, 13.
local intervals = {
	{ name = "root", degrees = { "1" } },
	{ name = "minor second", degrees = { "♭2", "♯1" }, extension = "♭9" },
	{ name = "major second", degrees = { "2" }, extension = "9" },
	{ name = "minor third", degrees = { "♭3", "♯2" }, extension = "♯9" },
	{ name = "major third", degrees = { "3", "♭4" } },
	{ name = "perfect fourth", degrees = { "4" }, extension = "11" },
	{ name = "tritone", degrees = { "♭5", "♯4" }, extension = "♯11" },
	{ name = "perfect fifth", degrees = { "5" } },
	{ name = "minor sixth", degrees = { "♭6", "♯5" }, extension = "♭13" },
	{ name = "major sixth", degrees = { "6", "𝄫7" }, extension = "13" },
	{ name = "minor seventh", degrees = { "♭7", "♯6" } },
	{ name = "major seventh", degrees = { "7" } },
	{ name = "octave", degrees = { "8" } },
}

-- The MIDI number of a tone in an octave. MIDI starts counting at C-1,
-- so octave 4 starts at (4 + 1) * 12 = 60: middle C.
local function midi(octave, tone)
	return (octave + 1) * 12 + tone
end

-- daw.note.D4 is 62: every letter, with each accidental, in every
-- octave. A letter keeps its octave when an accidental moves it: Cb4
-- is B3.
local note = {}
for octave = 0, 9 do
	for i, letter in ipairs(naturals) do
		note[letter .. octave] = midi(octave, major[i])
		for _, accidental in pairs(accidentals) do
			note[letter .. accidental.ascii .. octave] = midi(octave, major[i]) + accidental.offset
		end
	end
end

-- The alphabet rule: degree n of a scale is written with a spelling
-- numbered n. Lydian's 4th degree is a kind of 4, so "♯4", never "♭5".
local function spell(degree, tone)
	for _, spelling in ipairs(intervals[tone + 1].degrees) do
		if spelling:match("%d+$") == tostring(degree) then
			return spelling
		end
	end
	-- a tone outside the scale has no degree (nil), so none matches
	return intervals[tone + 1].degrees[1]
end

return daw.system({
	tones = 12,
	intervals = intervals,
	letters = letters,
	accidentals = accidentals,
	note = note,
	spell = spell,

	-- A chord numeral's case picks its triad: V is major, v minor. Each
	-- names chord tones by their spelling in `intervals`, root first.
	triads = {
		major = { "1", "3", "5" }, -- C E G
		minor = { "1", "♭3", "5" }, -- C E♭ G
	},

	-- Which chord tone sits in the bass: `bass` counts chord tones from
	-- the chord's root (3 is its third), not degrees of the key.
	inversions = {
		{ name = "root position", bass = 1 },
		{ name = "first inversion", bass = 3 },
		{ name = "second inversion", bass = 5 },
		{ name = "third inversion", bass = 7 },
	},
})
