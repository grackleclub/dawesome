-- An instrument: a wavetable swept by an LFO. Hold a key to hear the timbre move.
--   local keys = synth.input.keyboard()
--   keys:connect(synth.instruments.sweep)
--   return synth.scene({ input = { keys } })

return synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.waves.sine, synth.waves.saw, synth.waves.square },
		position = 0.5,
		position_mod = synth.lfo({
			wave = synth.waves.triangle,
			rate = 0.5, -- Hz
			depth = 0.5,
		}),
	}),
	envelope = synth.envelope({ attack = 20, release = 400 }),
	voice_count = 4,
})
