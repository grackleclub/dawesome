-- expect: 2 ErrorKind::Spec { from: "table", to: "osc", problem: Entry { field: "waveforms", expected: "list of waveforms" } }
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
