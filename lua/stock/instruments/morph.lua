return synth.instrument({
	name = "morph",
	oscillator = synth.osc({
		waveforms = { synth.wave.saw, synth.wave.sine },
		position = 0.5,
		position_mod = synth.lfo({ wave = synth.wave.sine, rate = 1 / 0.6, depth = 0.5 }),
	}),
	envelope = synth.envelope({ attack = 10, release = 400 }),
})
