-- expect: `waveforms` is empty; give at least one
local a = synth.instrument({
	oscillator = synth.osc({ waveforms = {} }),
})
return synth.scene({
	play = {
		synth.sequence({ steps = { a:note(60) } }),
	},
})
