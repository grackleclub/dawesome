-- An instrument: a wavetable swept by an LFO. Hold a key to hear the timbre move.
--   local keys = daw.input.keyboard()
--   keys:connect(daw.instrument.sweep)
--   return daw.scene({ input = { keys } })

return daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.sine, daw.wave.saw, daw.wave.square },
		position = 0.5,
		position_mod = daw.lfo({
			wave = daw.wave.triangle,
			rate = 0.5, -- Hz
			depth = 0.5,
		}),
	}),
	envelope = daw.envelope({ attack = 20, release = 400 }),
	voice_count = 4,
})
