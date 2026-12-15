local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { require("waves.sine"), require("waves.saw"), require("waves.square") },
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
