-- Inputs: keyboard, midi, audio.
---@class synth.input
local input = {
	audio = require("synth.input.audio"),
	keyboard = require("synth.input.keyboard"),
	midi = require("synth.input.midi"),
}

return input
