-- An instrument's oscillator: one waveform is a fixed cycle, and several are
-- cycles blended by `position`. Rust bakes each waveform at load.
-- A waveform is a shape: phase (0.0 to 1.0) to amplitude (-1.0 to 1.0).
---@alias daw.Waveform fun(phase: number): number

local construct = require("daw.construct")

local defaults -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")
-- requires a stock module, or its built-in copy when missing
local stock = require("daw.stock")

---@class daw.osc
---@overload fun(opts?: daw.Osc): daw.Osc
local osc = setmetatable({}, {
	__call = function(_, opts)
		local out = construct("osc", site(), opts, defaults)
		if out.waveforms == nil then
			out.waveforms = { stock("wave.square", "the default wave for an osc with no waveforms") }
		end
		-- filled into an LFO a field holds, wherever the LFO leaves them out
		for field, fill in pairs(require("daw.defaults").osc) do
			local lfo = out[field]
			if type(lfo) == "table" then
				-- filled on a copy: the scene's own table is left alone
				local filled = {}
				for key, value in pairs(fill) do
					filled[key] = value
				end
				for key, value in pairs(lfo) do
					filled[key] = value
				end
				out[field] = setmetatable(filled, getmetatable(lfo))
			end
		end
		return out
	end,
})

-- n waveforms make n - 1 transitions, spaced evenly over `position` 0 to 1.
-- With one waveform, `slopes`, `position`, and `position_mod` do nothing.
---@class daw.Osc
---@field waveforms? daw.Waveform[] one cycle each, in order
---@field slopes? daw.Curve[] transition i uses slopes[(i - 1) % #slopes + 1]; none is linear
---@field position? number 0 to 1: where between the first and last waveform a note sounds
---@field position_mod? daw.Lfo moves `position` while notes sound; `depth` defaults to settings.lua's `osc.position_mod.depth_default`

-- waveforms: wave/square.lua when none are given
defaults = {
	slopes = {},
	position = 0,
}

return osc
