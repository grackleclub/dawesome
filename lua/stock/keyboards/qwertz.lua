-- A keyboard layout. A scene plays it with
--   synth.input.keyboard({ layout = require("keyboards.qwertz") })
return synth.input.keyboard.grid({
	template = {
		name = "qwertz",
		anchor = "a",
		rows = { "yxcvbnm,.", "asdfghjklö", "qwertzuiop", "1234567890" },
		shifted = { "YXCVBNM;:", "ASDFGHJKLÖ", "QWERTZUIOP", '!"§$%&/()=' },
		octave_down = { "ß", "?" },
		-- right of ü: the key right of ß is a dead accent
		octave_up = { "+", "*" },
		help = { "-", "_" },
	},
	-- offset = 5, -- semitones between rows
	-- note = 69, -- MIDI note of the anchor key
})
