-- expect: `waveforms` is missing or not a list of waveforms
local a = synth.instrument({
	oscillator = synth.osc({ waveforms = { 3 } }),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
