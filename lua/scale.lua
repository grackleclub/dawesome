-- A scale is the tones above its root that music in it uses, counted
-- in tones of one system: { 0, 2, 4, 5, 7, 9, 11 } is the major scale.
-- Which scales there are lives in stock files: scale/ionian.lua.

local fail = ...

local construct = require("daw.construct")
local key = require("daw.key")
local vet = require("daw.vet")

local methods, tone_at, degree_at -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

---@class daw.ScaleOpts
---@field system daw.System whose tones these are
---@field tones integer[] tones above the root, rising from 0, within one period
---@field nickname? string shown in views; never looked up

---@class daw.Scale: daw.ScaleOpts
---@field parent? daw.Scale the scale this is a mode of
---@field degree? integer the parent's degree this mode starts on
local Scale = {}

local kind, whole = vet.kind, vet.whole

local fields = { system = true, tones = true, nickname = true, parent = true, degree = true }

-- whole numbers rising from 0, each below the period
local function rising(tones, period)
	if type(tones) ~= "table" or tones[1] ~= 0 then
		return false
	end
	for i, tone in ipairs(tones) do
		if not whole(tone) or tone >= period or (i > 1 and tone <= tones[i - 1]) then
			return false
		end
	end
	return true
end

local function make(opts, at)
	local ok = type(opts) == "table"
	local unknown = ok and vet.unknown(opts, fields)
	if unknown then
		fail("scale_unknown_field", { field = unknown })
	end
	ok = ok
		and kind(opts.system) == "system"
		and rising(opts.tones, opts.system.tones)
		and (opts.nickname == nil or type(opts.nickname) == "string")
	if not ok then
		fail("scale_shape")
	end
	local made = construct("scale", at, opts, {})
	getmetatable(made).__index = methods
	-- for a key's notes and an input's grid, unchecked
	getmetatable(made).tone_at = tone_at
	getmetatable(made).degree_at = degree_at
	return made
end

---@class daw.scale
---@overload fun(opts: daw.ScaleOpts): daw.Scale
local scale = setmetatable({}, {
	__call = function(_, opts)
		return make(opts, site())
	end,
})

local function check(self)
	if kind(self) ~= "scale" then
		fail("scale_with_dot")
	end
end

-- The same tones heard from degree `n`: dorian is ionian from its 2nd.
-- Rotation in two loops: copy from degree n to the end, then 1 to n - 1
-- a period higher, since they now sit above the rest. Subtracting the
-- new first tone starts the mode at 0.
---@param n integer from 1 to the scale's length
---@param opts? { nickname?: string }
---@return daw.Scale # remembers this scale as `parent`, and `n` as `degree`
function Scale:mode(n, opts)
	check(self)
	local count = #self.tones
	if not whole(n) or n < 1 or n > count then
		fail("mode_out_of_range", { count = count })
	end
	local given, unknown = vet.options(opts, { nickname = true })
	if unknown then
		fail("mode_unknown_field", { field = unknown })
	end

	local tones = vet.rotate(self.tones, n, self.system.tones)
	local first = tones[1]
	for i, tone in ipairs(tones) do
		tones[i] = tone - first
	end

	return make({
		system = self.system,
		tones = tones,
		nickname = given.nickname,
		parent = self,
		degree = n,
	}, site())
end

-- This scale on a tonic: a key. `daw.scale.dorian:on(daw.note.D4)` is D dorian.
---@param tonic integer the note of degree 1; fixes the register too
---@param opts? { spelled?: daw.Sharp|daw.Flat }
---@return daw.Key
function Scale:on(tonic, opts)
	check(self)
	return getmetatable(key).on(self, tonic, opts, site())
end

-- Tones above the root of degree `n`, any whole number: 0 is the degree
-- below the root, an octave down.
function tone_at(self, n)
	local length = #self.tones
	return math.floor((n - 1) / length) * self.system.tones + self.tones[(n - 1) % length + 1]
end

-- The degree `tones` above the root, or the one below it when that tone
-- is not in the scale: 6 tones is degree 4 of major, the 4th.
function degree_at(self, tones)
	local period = self.system.tones
	local count = 0
	for _, tone in ipairs(self.tones) do
		if tone <= tones % period then
			count = count + 1
		end
	end
	return math.floor(tones / period) * #self.tones + count
end

methods = Scale

return scale
