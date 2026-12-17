local value = ...
local meta = type(value) == "table" and getmetatable(value)
if meta and type(meta.constant) == "string" then
	return meta.constant
end
if type(value) == "string" then
	return string.format("%q", value)
end
if type(value) == "boolean" then
	return tostring(value)
end
if type(value) == "number" then
	for digits = 15, 17 do
		local text = string.format("%." .. digits .. "g", value)
		if tonumber(text) == value then
			return text
		end
	end
end
