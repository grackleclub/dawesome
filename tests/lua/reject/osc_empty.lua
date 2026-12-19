-- expect: 2 ErrorKind::Spec { from: "table", to: "osc", problem: NoWaveforms }
local a = daw.instrument({
	oscillator = daw.osc({ waveforms = {} }),
})
return daw.scene({
	play = {
		daw.sequence({ steps = { a:note(60) } }),
	},
})
