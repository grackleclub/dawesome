-- Inputs: keyboard, audio.
---@class synth.input
local input = {
	audio = require("synth.input.audio"),
	keyboard = require("synth.input.keyboard"),
}

-- A scene's `input` entry: a note source, such as the keyboard.
---@alias synth.Source synth.Keyboard

return input
