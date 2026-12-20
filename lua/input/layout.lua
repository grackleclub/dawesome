-- A layout's presses as notes: degrees through the input's key, or with
-- no key chromatic from the layout's own `note`, so each press plays as
-- pressed. Not part of `daw`; the input constructors use it.

local fail = ...

local scale = require("daw.scale")
-- requires a stock module, or its built-in copy when missing
local stock = require("daw.stock")

-- Degree n of `key`, below 1 too: degree 0 is its last tone an octave down.
local function note(key, n)
	local tones = key.scale.tones
	local octaves = math.floor((n - 1) / #tones)
	return key.tonic + octaves * key.scale.system.tones + tones[(n - 1) % #tones + 1]
end

-- Every tone in a row; built here, so an older home without scale/ still plays.
local function chromatic(tonic)
	local system = stock("system.tone_12", "playing an input with no key")
	local tones = {}
	for tone = 0, system.tones - 1 do
		tones[#tones + 1] = tone
	end
	return scale({ system = system, tones = tones }):on(tonic)
end

-- `layout` with `notes` for its `degrees`, or nil for a layout that has
-- none and plays every press as pressed.
---@param layout table
---@param key? daw.Key
---@return table?
return function(layout, key)
	if type(layout) ~= "table" or type(layout.degrees) ~= "function" then
		return nil
	end
	local meta = type(key) == "table" and getmetatable(key)
	if key ~= nil and (type(meta) ~= "table" or meta.kind ~= "key") then
		fail("input_key")
	end
	key = key or chromatic(layout.note)
	local notes = {}
	for press, degree in pairs(layout.degrees(key.scale)) do
		local n = note(key, degree)
		if n >= 0 and n <= 127 then
			notes[press] = n
		end
	end
	local out = {}
	for field, value in pairs(layout) do
		if field ~= "degrees" and field ~= "note" then
			out[field] = value
		end
	end
	out.notes = notes
	return out
end
