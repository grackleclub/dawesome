-- A temperament is what each step of a period sounds like: a list of
-- frequency ratios from the root (1) up to the period (2 for an octave).
local construct = require("daw.construct")

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

---@class daw.Temperament
---@field ratios number[] one ratio per step, root first, period last

---@class daw.temperament
---@overload fun(opts: daw.Temperament): daw.Temperament
local temperament = setmetatable({}, {
	__call = function(_, opts)
		return construct("temperament", site(), opts, {})
	end,
})

-- Equal temperament: the period split into `divisions` equal steps.
---@param divisions integer steps per period; 12 is the usual semitone
---@param period? number the ratio the pattern repeats at: 2 is the octave (default); 3 is Bohlen-Pierce's tritave
---@return daw.Temperament
function temperament.equal(divisions, period)
	period = period or 2
	local ratios = {}
	for k = 0, divisions do
		ratios[k + 1] = period ^ (k / divisions)
	end
	return construct("temperament", site(), { ratios = ratios }, {})
end

return temperament
