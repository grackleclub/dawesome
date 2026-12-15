local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { require("waves.saw") },
		position_mod = synth.lfo({}),
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
