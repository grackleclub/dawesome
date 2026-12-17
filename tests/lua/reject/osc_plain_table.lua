-- expect: - ErrorKind::PlainTable { expected: "osc" }
local a = synth.instrument({
	oscillator = { waveforms = { synth.wave.sine } },
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
