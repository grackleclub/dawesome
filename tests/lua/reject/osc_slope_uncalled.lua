-- expect: osc slopes[1] returned a function, not a number
local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { require("waves.sine"), require("waves.saw") },
		slopes = { synth.slope.exponential },
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
