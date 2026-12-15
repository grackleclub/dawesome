local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { require("waves.sine"), require("waves.saw") },
		position_mod = synth.lfo({ wave = require("waves.sine"), rate = 0.5, depth = 0.3 }),
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
