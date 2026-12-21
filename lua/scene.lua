local construct = require("daw.construct")

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")
-- requires a stock module, or its built-in copy when missing
local stock = require("daw.stock")

---@class daw.scene
---@overload fun(opts?: daw.Scene): daw.Scene
local scene = setmetatable({}, {
	__call = function(_, opts)
		local out = construct("scene", site(), opts, require("daw.defaults").scene)
		if out.tuning == nil then
			out.tuning = stock("tuning.equal_a440", "the default tuning for a scene with no tuning")
		end
		-- a chord no sequence's key played waits for the scene's
		local bind = getmetatable(require("daw.sequence")).bind
		if type(out.play) == "table" then
			local play = {}
			for i, value in pairs(out.play) do
				play[i] = require("daw.vet").kind(value) == "sequence" and bind(value, out.key) or value
			end
			out.play = play
		end
		return out
	end,
})

-- What a file returns: everything that belongs to the whole setup.
---@class daw.Scene
---@field bpm? number the one tempo every sequence follows
---@field play? daw.Sequence[] started together on their first step
---@field input? daw.Input[] inputs, e.g. the keyboard
---@field tuning? daw.Tuning tuning/equal_a440.lua when none is given
---@field filter? daw.Filter runs on the summed output
---@field key? daw.Key plays chords no sequence's key did, roots notes with no key, and names the notes views show; without one, each tone's first spelling and a root of C4
---@field show? table<daw.Instrument, daw.Monitor[]> the monitors an instrument's node shows at start, over tui.monitor.show.voice

return scene
