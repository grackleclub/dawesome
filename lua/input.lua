-- Inputs: keyboard, midi, audio.
---@class daw.input
local input = {
	audio = require("daw.input.audio"),
	keyboard = require("daw.input.keyboard"),
	midi = require("daw.input.midi"),
}

return input
