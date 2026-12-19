-- An instrument. A scene plays it with
--   local lead = daw.instrument.lead
--   return daw.scene({ play = { daw.sequence({ steps = { lead:note(60) } }) } })
-- Copy this file to start another; its file name is its name.

return daw.instrument({
	oscillator = daw.osc({ waveforms = { daw.wave.sine } }), -- wave/ has more
	envelope = daw.envelope({
		attack = 5, -- ms
		release = 200, -- ms
		-- decay = 100, -- ms
		-- sustain = 0.7, -- 0 to 1
		-- attack_curve = daw.slope.exponential(2),
	}),
	voice_count = 4, -- notes at once; 1 is mono
	-- name = "lead", -- shown in reports; the file name is shown otherwise
})
