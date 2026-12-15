local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.waves.sine, synth.waves.saw },
		position_mod = synth.lfo({ wave = synth.waves.sine, rate = 0.5, depth = 0.3 }),
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
