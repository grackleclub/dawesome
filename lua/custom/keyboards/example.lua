-- A keyboard of your own. A scene uses it with
--   local keys = synth.custom.keyboards.example
--   keys:connect(lead)
--   return synth.scene({ input = { keys } })

return synth.input.keyboard({
	-- qwerty, qwertz, azerty, dvorak, colemak, or your own { name, notes, ... }
	layout = synth.input.keyboard.qwerty,
	-- octave = 0, -- start shift
	-- octave_low = 2, -- octaves down from the start
	-- octave_high = 3, -- octaves up from the start
	-- octave_up = { "pageup" },
	-- octave_down = { "pagedown" },
})
