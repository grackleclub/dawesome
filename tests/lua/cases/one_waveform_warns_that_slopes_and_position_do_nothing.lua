local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { require("waves.saw") },
		slopes = { synth.slope.linear() },
		position = 0.5,
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
