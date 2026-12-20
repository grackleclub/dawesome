-- A layout's presses as notes: degrees through the input's key, or with
-- no key chromatic from the layout's own `note`, so each press plays as
-- pressed. Not part of `daw`; the input constructors use it.

local fail = ...

local shape = require("daw.shape")
-- requires a stock module, or its built-in copy when missing
local stock = require("daw.stock")

-- `layout` with `notes` for its `degrees`, or nil for a layout that has
-- none and plays every press as pressed.
---@param layout table
---@param key? daw.Key
---@return table?
return function(layout, key)
	if type(layout) ~= "table" or type(layout.degrees) ~= "function" then
		return nil
	end
	if key ~= nil and shape.kind(key) ~= "key" then
		fail("input_key")
	end
	key = key or stock("scale.chromatic", "playing an input with no key"):on(layout.note)
	local note_at = getmetatable(key).note_at
	local notes = {}
	for press, degree in pairs(layout.degrees(key.scale)) do
		local n = note_at(key, degree)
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
