local fail = ...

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
		local sequence = getmetatable(require("daw.sequence"))
		if type(out.play) == "table" then
			local play, changed = {}, false
			for i, value in ipairs(out.play) do
				local meta = type(value) == "table" and getmetatable(value)
				if type(meta) == "table" and meta.kind == "sequence" and sequence.pending(value) then
					if out.key == nil then
						fail("pending_without_key", { at = tostring(meta.at) })
					end
					value = sequence.bind(value, out.key)
					changed = true
				end
				play[i] = value
			end
			if changed then
				out.play = play
			end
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

return scene
