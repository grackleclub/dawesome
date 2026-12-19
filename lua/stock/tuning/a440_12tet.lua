-- A tuning: any function from MIDI note to Hz. A scene uses it with
--   return daw.scene({ tuning = daw.tuning.a440_12tet })

return daw.tuning.equal({
	reference_hz = 440, -- Hz of the reference note
	-- reference_note = 69, -- MIDI; 69 is A4
	-- tones = 12, -- notes per octave
})
