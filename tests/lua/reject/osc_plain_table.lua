-- expect: - ErrorKind::PlainTable { expected: "osc" }
local a = daw.instrument({
	oscillator = { waveforms = { daw.wave.sine } },
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
