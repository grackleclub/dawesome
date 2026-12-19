-- expect: 2 ErrorKind::Spec { from: "table", to: "osc", problem: Entry { field: "waveforms", expected: "list of waveforms" } }
local a = daw.instrument({
	oscillator = daw.osc({ waveforms = { 3 } }),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
