-- Quick checks the builders share, so a mistake is named where it is
-- made. Not part of `daw`; each builder raises its own fault, so the
-- fault names the builder. Rust does the real validation.

local vet = {}

-- The kind a constructor stamped on `value`, or nil.
---@return string?
function vet.kind(value)
	local meta = type(value) == "table" and getmetatable(value)
	return type(meta) == "table" and meta.kind or nil
end

---@return boolean
function vet.whole(value)
	return type(value) == "number" and value == math.floor(value)
end

-- A field of `opts` not in `allowed`, or nil.
---@param opts table
---@param allowed table<string, true>
---@return string?
function vet.unknown(opts, allowed)
	for field in pairs(opts) do
		if not allowed[field] then
			return tostring(field)
		end
	end
	return nil
end

-- `opts` as a plain table of options, nil as none. Anything else is named
-- as its kind, so `:on(60, daw.sharp)` reports `sharp`, not a table.
-- Returns the options and the first field not in `allowed`, or nil.
---@param opts any
---@param allowed table<string, true>
---@return table, string?
function vet.options(opts, allowed)
	opts = opts or {}
	local plain = type(opts) == "table" and vet.kind(opts) == nil
	local given = plain and opts or { [vet.kind(opts) or type(opts)] = true }
	return given, vet.unknown(given, allowed)
end

-- `list` from its `n`th entry, then the entries before it a `period` higher.
---@param list number[]
---@param n integer
---@param period number
---@return number[]
function vet.rotate(list, n, period)
	local out = {}
	for i = n, #list do
		out[#out + 1] = list[i]
	end
	for i = 1, n - 1 do
		out[#out + 1] = list[i] + period
	end
	return out
end

return vet
