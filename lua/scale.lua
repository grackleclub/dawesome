-- A scale is the tones above its root that music in it uses, counted
-- in tones of one system: { 0, 2, 4, 5, 7, 9, 11 } is the major scale.
-- Which scales there are lives in stock files: scale/ionian.lua.

local fail = ...

local construct = require("daw.construct")
local key = require("daw.key")

local methods -- defined below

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

local function kind(value)
	local meta = type(value) == "table" and getmetatable(value)
	return type(meta) == "table" and meta.kind or nil
end

local function whole(value)
	return type(value) == "number" and value == math.floor(value)
end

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
	if ok then
		for field in pairs(opts) do
			if not fields[field] then
				fail("scale_unknown_field", { field = tostring(field) })
			end
		end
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
	-- options are a plain table; anything else is named as its kind
	opts = opts or {}
	local given = type(opts) == "table" and kind(opts) == nil and opts or { [kind(opts) or type(opts)] = true }
	for field in pairs(given) do
		if field ~= "nickname" then
			fail("mode_unknown_field", { field = tostring(field) })
		end
	end

	local period = self.system.tones
	local tones = {}
	for i = n, count do
		tones[#tones + 1] = self.tones[i]
	end
	for i = 1, n - 1 do
		tones[#tones + 1] = self.tones[i] + period
	end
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

methods = Scale

return scale
