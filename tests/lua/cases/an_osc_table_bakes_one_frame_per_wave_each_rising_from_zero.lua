local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.waves.sine, synth.waves.saw, synth.waves.square },
		slopes = { synth.slope.exponential(3) },
		position = 0.25,
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
