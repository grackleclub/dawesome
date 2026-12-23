local function literal(value)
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
	if type(value) == "table" and not meta then
		local items = {}
		-- a table of names, as tui.color, each key in order
		if next(value) ~= nil and #value == 0 then
			local keys = {}
			for key in pairs(value) do
				if type(key) ~= "string" or not key:match("^[%a_][%w_]*$") then
					return nil
				end
				table.insert(keys, key)
			end
			table.sort(keys)
			for _, key in ipairs(keys) do
				local text = literal(value[key])
				if not text then
					return nil
				end
				table.insert(items, key .. " = " .. text)
			end
			return "{ " .. table.concat(items, ", ") .. " }"
		end
		for key in pairs(value) do
			if type(key) ~= "number" or key < 1 or key > #value then
				return nil
			end
		end
		for _, item in ipairs(value) do
			local text = literal(item)
			if not text then
				return nil
			end
			table.insert(items, text)
		end
		if #items == 0 then
			return "{}"
		end
		return "{ " .. table.concat(items, ", ") .. " }"
	end
end

return literal(...)
