-- Chords: notes from a key, named by roman numeral. A bound chord comes
-- from a key (`d.chord.V`) and is concrete notes; an unbound one
-- (`daw.chord.V`, `daw.degree(3)`) waits for the key of the sequence that
-- plays it, or of the sequence whose chain holds that one. The triads
-- themselves are the system's, as stock Lua.

local fail = ...

local construct = require("daw.construct")
local shape = require("daw.shape")

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

local bound_methods, unbound_methods -- defined below

---@class daw.Chord
---@field notes integer[] note numbers, lowest first
---@field key daw.Key the key it came from

---@class daw.UnboundChord
---@field numeral? string a roman numeral, as `V` or `ii`
---@field degree? integer a key degree, for `daw.degree(n)`
---@field bass? integer|daw.Chord|daw.UnboundChord from `:over`

local kind, whole = shape.kind, shape.whole

-- Worked out once per system and quality, and once per key.
local cache = { triads = setmetatable({}, { __mode = "k" }), numerals = setmetatable({}, { __mode = "k" }) }

local function bound(notes, key, at)
	local made = construct("chord", at, { notes = notes, key = key }, {})
	getmetatable(made).__index = bound_methods
	return made
end

local function unbound(fields, at)
	local made = construct("unbound", at, fields, {})
	getmetatable(made).__index = unbound_methods
	return made
end

local romans = { I = 1, V = 5, X = 10 }

-- A roman numeral's value, or nil: "IV" is 4, "VII" 7.
local function roman(text)
	local total = 0
	for i = 1, #text do
		local value = romans[text:sub(i, i)]
		if value == nil then
			return nil
		end
		local next = romans[text:sub(i + 1, i + 1)]
		total = total + ((next and next > value) and -value or value)
	end
	return total > 0 and total or nil
end

-- A numeral's degree and triad: upper case is major, lower minor.
local function numeral_of(text)
	if type(text) ~= "string" then
		return nil
	end
	local quality = (text == text:upper() and "major") or (text == text:lower() and "minor") or nil
	local degree = roman(text:upper())
	if quality == nil or degree == nil then
		return nil
	end
	return degree, quality
end

-- The tones above a root that a triad's spellings name, read off the
-- system's intervals: { "1", "♭3", "5" } is 0, 3, 7 in 12-tone.
local function triad(system, quality)
	local known = cache.triads[system]
	if known and known[quality] then
		return known[quality]
	end
	local spellings = type(system.triads) == "table" and system.triads[quality] or nil
	if type(spellings) ~= "table" or type(system.intervals) ~= "table" then
		fail("system_triad", { quality = quality })
		return {}
	end
	local tones = {}
	for i, spelling in ipairs(spellings) do
		for tone, interval in ipairs(system.intervals) do
			for _, degree in ipairs(interval.degrees or {}) do
				if degree == spelling then
					tones[i] = tone - 1
				end
			end
		end
		if tones[i] == nil then
			fail("system_triad", { quality = quality })
		end
	end
	cache.triads[system] = known or {}
	cache.triads[system][quality] = tones
	return tones
end

-- `key.chord.V`: the triad on the key's 5th degree, its quality by case.
local function numeral(key, text, at)
	local degree, quality = numeral_of(text)
	if degree == nil then
		fail("chord_numeral", { numeral = tostring(text) })
	end
	local root = getmetatable(key).note_at(key, degree)
	local notes = {}
	for i, tone in ipairs(triad(key.scale.system, quality)) do
		notes[i] = root + tone
	end
	return bound(notes, key, at)
end

-- `key.chord`, whose fields are numerals on that key.
local function on(key)
	if cache.numerals[key] == nil then
		cache.numerals[key] = setmetatable({}, {
			__index = function(_, text)
				return numeral(key, text, site())
			end,
		})
	end
	return cache.numerals[key]
end

---@class daw.chord
---@field [string] daw.UnboundChord a numeral, as `daw.chord.V`: the triad on that degree of whatever key plays it
local chord = setmetatable({}, {
	__index = function(_, text)
		if numeral_of(text) == nil then
			fail("chord_numeral", { numeral = tostring(text) })
		end
		return unbound({ numeral = text }, site())
	end,
	-- for `key.chord` and `key:degree`
	on = on,
	bound = bound,
	-- `daw.degree`: scale degree `n` of whatever key plays it, as a
	-- one-tone chord
	degree = function(n)
		if not whole(n) or n < 1 then
			fail("degree_out_of_range")
		end
		return unbound({ degree = n }, site())
	end,
})

---@class daw.Chord
local Bound = {}

local function check_bound(self)
	if kind(self) ~= "chord" then
		fail("chord_with_dot")
	end
end

-- The chord with another note in the bass. A whole number is a chord
-- tone counted from the root (3 is its third: first inversion), and the
-- tones below it move up a period. A chord, such as `d:degree(5)`, puts
-- its lowest note in the bass, below the root: a slash chord.
---@param bass integer|daw.Chord|daw.UnboundChord
---@return daw.Chord
function Bound:over(bass)
	check_bound(self)
	local period = self.key.scale.system.tones
	local notes = self.notes
	if kind(bass) == "unbound" then
		bass = (bass --[[@as daw.UnboundChord]]):resolve(self.key)
	end
	if kind(bass) == "chord" then
		local low = bass.notes[1]
		while low >= notes[1] do
			low = low - period
		end
		while low + period < notes[1] do
			low = low + period
		end
		local out = { low }
		for _, note in ipairs(notes) do
			out[#out + 1] = note
		end
		return bound(out, self.key, site())
	end
	local index = whole(bass) and (bass + 1) / 2 or nil
	if index == nil or index ~= math.floor(index) or index < 1 or index > #notes then
		fail("chord_over", { count = #notes })
	end
	return bound(shape.rotate(notes, index, period), self.key, site())
end

---@class daw.UnboundChord
local Unbound = {}

local function check_unbound(self)
	if kind(self) ~= "unbound" then
		fail("chord_with_dot")
	end
end

-- The same chord with `bass` in the bass, once a key plays it.
---@param bass integer|daw.Chord|daw.UnboundChord
---@return daw.UnboundChord
function Unbound:over(bass)
	check_unbound(self)
	local kinds = { chord = true, unbound = true }
	if not (whole(bass) or kinds[kind(bass)]) then
		fail("chord_over", { count = 0 })
	end
	return unbound({ numeral = self.numeral, degree = self.degree, bass = bass }, site())
end

-- This chord in `key`: concrete notes.
---@param key daw.Key
---@return daw.Chord
function Unbound:resolve(key)
	check_unbound(self)
	local out
	if self.numeral ~= nil then
		out = numeral(key, self.numeral, getmetatable(self).at)
	else
		out = bound(key:degree(self.degree).notes, key, getmetatable(self).at)
	end
	if self.bass ~= nil then
		out = out:over(self.bass)
	end
	return out
end

bound_methods = Bound
unbound_methods = Unbound

return chord
