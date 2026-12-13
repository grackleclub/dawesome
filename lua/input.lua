-- Inputs: keyboard, audio.
---@class synth.input
local input = {
	audio = require("synth.input.audio"),
	keyboard = require("synth.input.keyboard"),
}

-- What a scene's `input` lists: a value that makes notes and sends them to
-- the instruments it is connected to.
---@alias synth.Source synth.Keyboard

return input
