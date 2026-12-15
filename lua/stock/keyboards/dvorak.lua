-- A keyboard layout. A scene plays it with
--   synth.input.keyboard({ layout = require("keyboards.dvorak") })
return synth.input.keyboard.grid({
	template = {
		name = "dvorak",
		anchor = "a",
		rows = { ";qjkxbmwv", "aoeuidhtns", "',.pyfgcrl", "1234567890" },
		shifted = { ":QJKXBMWV", "AOEUIDHTNS", '"<>PYFGCRL', "!@#$%^&*()" },
		octave_down = { "[", "{" },
		octave_up = { "]", "}" },
		-- qwerty's spot is z
		help = { "/", "?" },
	},
	-- offset = 5, -- semitones between rows
	-- note = 69, -- MIDI note of the anchor key
})
