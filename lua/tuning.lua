-- A tuning is a temperament pinned to a frequency. Rust bakes it into Hz for
-- every MIDI note at load: the reference note sounds at exactly its Hz, and
-- every other note is the root times its ratio.
local construct = require("daw.construct")

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

---@class daw.TuningReference
---@field note integer MIDI note number; 69 is A4
---@field hz number what that note sounds at, exactly

---@class daw.Tuning
---@field temperament daw.Temperament the ratio of each tone
---@field reference daw.TuningReference the one note pinned to a frequency
---@field root? integer MIDI note where ratio 1 sits (default 60, C4)

---@class daw.tuning
---@overload fun(opts: daw.Tuning): daw.Tuning
local tuning = setmetatable({}, {
	__call = function(_, opts)
		local out = construct("tuning", site(), opts, {})
		-- until notes carry the key they were played in, there is no
		-- tonic to count from
		if out.root == nil then
			out.root = 60
		end
		return out
	end,
})

return tuning
