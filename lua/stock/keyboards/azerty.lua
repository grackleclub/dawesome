-- A keyboard layout. A scene plays it with
--   synth.input.keyboard({ layout = require("keyboards.azerty") })
return synth.input.keyboard.grid({
	template = {
		name = "azerty",
		anchor = "q",
		rows = { "wxcvbn,;:", "qsdfghjklm", "azertyuiop", "&é\"'(-è_çà" },
		shifted = { "WXCVBN?./", "QSDFGHJKLM", "AZERTYUIOP", "1234567890" },
		octave_down = { ")", "°" },
		octave_up = { "=", "+" },
		help = { "!", "§" },
	},
	-- offset = 5, -- semitones between rows
	-- note = 69, -- MIDI note of the anchor key
})
