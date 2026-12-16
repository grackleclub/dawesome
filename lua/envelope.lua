-- Attack, Decay, Sustain, Release (ADSR) envelope generator,
-- defined as a table of parameters and first-class functions,
-- baked by Rust into an amplitude curve at load.
local construct = require("synth.construct")

local defaults -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("synth.site")
-- requires a stock module, or its built-in copy when missing
local stock = require("synth.stock")

local curves = { "attack_curve", "decay_curve", "release_curve" }

---@class synth.envelope
---@overload fun(opts?: synth.Envelope): synth.Envelope
local envelope = setmetatable({}, {
	__call = function(_, opts)
		local out = construct("envelope", site(), opts, defaults)
		for _, field in ipairs(curves) do
			if out[field] == nil then
				out[field] = stock("slopes.linear", "the default curve for an envelope with no " .. field)
			end
		end
		return out
	end,
})

---@class synth.Envelope
---@field attack? number ms
---@field attack_curve? synth.Curve
---@field decay? number ms
---@field decay_curve? synth.Curve
---@field sustain? number 0.0 to 1.0
---@field release? number ms
---@field release_curve? synth.Curve
-- a gate, its clicks smoothed off; 0 keeps a click
defaults = {
	attack = 1, -- ms
	decay = 0, -- ms
	sustain = 1, -- 0.0 to 1.0
	release = 1, -- ms
}

return envelope
