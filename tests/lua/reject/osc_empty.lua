-- expect: 2 ErrorKind::Spec { from: "table", to: "osc", problem: NoWaveforms }
local a = synth.instrument({
	oscillator = synth.osc({ waveforms = {} }),
})
return synth.scene({
	play = {
		synth.sequence({ steps = { a:note(60) } }),
	},
})
