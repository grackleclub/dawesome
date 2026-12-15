-- expect: lfo.depth is 2; must be 0 to 1
local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { require("waves.sine"), require("waves.saw") },
		position_mod = synth.lfo({ depth = 2 }),
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
