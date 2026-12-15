-- expect: oscillator: expected an osc, got a plain table; build it with synth.osc({…})
local a = synth.instrument({
	oscillator = { waveforms = { require("waves.sine") } },
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
