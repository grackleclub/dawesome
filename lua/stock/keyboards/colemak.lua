-- A keyboard layout. A scene plays it with
--   synth.input.keyboard({ layout = require("keyboards.colemak") })
return synth.input.keyboard.grid({
	template = {
		name = "colemak",
		anchor = "a",
		rows = { "zxcvbkm,.", "arstdhneio", "qwfpgjluy;", "1234567890" },
		shifted = { "ZXCVBKM<>", "ARSTDHNEIO", "QWFPGJLUY:", "!@#$%^&*()" },
		octave_down = { "-", "_" },
		octave_up = { "=", "+" },
		help = { "/", "?" },
	},
	-- offset = 5, -- semitones between rows
	-- note = 69, -- MIDI note of the anchor key
})
