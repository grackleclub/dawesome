-- Attack, Decay, Sustain, Release (ADSR) envelope generator,
-- defined as a table of parameters and first-class functions,
-- baked by Rust into an amplitude curve at load.
local construct = require("synth.construct")

-- `file:line` of whoever called the constructor, read by Rust
local site = require("synth.site")
-- requires a stock module, or its built-in copy when missing
local stock = require("synth.stock")

local fields = { "attack", "attack_curve", "decay", "decay_curve", "sustain", "release", "release_curve" }
local curves = { "attack_curve", "decay_curve", "release_curve" }

local function fill(out)
	local missing = false
	for _, field in ipairs(fields) do
		missing = missing or out[field] == nil
	end
	if not missing then
		return
	end
	local default = stock("envelope.default", "the defaults for an envelope's missing fields")
	if default == nil then
		-- envelope/default.lua's own envelope: a number it leaves out is
		-- named by Rust
		for _, field in ipairs(curves) do
			if out[field] == nil then
				out[field] = stock("slope.linear", "the default curve for an envelope with no " .. field)
			end
		end
		return
	end
	for _, field in ipairs(fields) do
		if out[field] == nil then
			out[field] = default[field]
		end
	end
end

---@class synth.envelope
---@overload fun(opts?: synth.Envelope): synth.Envelope
local envelope = setmetatable({}, {
	__call = function(_, opts)
		local out = construct("envelope", site(), opts, {})
		fill(out)
		return out
	end,
})

-- any field left out: envelope/default.lua's
---@class synth.Envelope
---@field attack? number ms
---@field attack_curve? synth.Curve
---@field decay? number ms
---@field decay_curve? synth.Curve
---@field sustain? number 0.0 to 1.0
---@field release? number ms
---@field release_curve? synth.Curve

return envelope
