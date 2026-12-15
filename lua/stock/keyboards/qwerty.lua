-- A keyboard layout. A scene plays it with
--   synth.input.keyboard({ layout = require("keyboards.qwerty") })
return synth.input.keyboard.grid({
	template = {
		name = "qwerty",
		anchor = "a",
		rows = { "zxcvbnm,.", "asdfghjkl;", "qwertyuiop", "1234567890" },
		shifted = { "ZXCVBNM<>", "ASDFGHJKL:", "QWERTYUIOP", "!@#$%^&*()" },
		octave_down = { "-", "_" },
		octave_up = { "=", "+" },
		help = { "/", "?" },
	},
	-- offset = 5, -- semitones between rows
	-- note = 69, -- MIDI note of the anchor key
})
