local construct = require("synth.construct")

local defaults -- defined below

-- `file:line` of whoever called the constructor, read by Rust
local site = require("synth.site")
-- requires a stock module, or its built-in copy when missing
local stock = require("synth.stock")

---@class synth.scene
---@overload fun(opts?: synth.Scene): synth.Scene
local scene = setmetatable({}, {
	__call = function(_, opts)
		local out = construct("scene", site(), opts, defaults)
		if out.tuning == nil then
			out.tuning = stock("tuning.a440_12tet", "the default tuning for a scene with no tuning")
		end
		return out
	end,
})

-- What a file returns: everything that belongs to the whole setup.
---@class synth.Scene
---@field bpm? number the one tempo every sequence follows
---@field play? synth.Sequence[] started together on their first step
---@field input? synth.Input[] inputs, e.g. the keyboard
---@field tuning? synth.Tuning tuning/a440_12tet.lua when none is given
---@field filter? synth.Filter runs on the summed output

defaults = {
	bpm = 120,
}

return scene
