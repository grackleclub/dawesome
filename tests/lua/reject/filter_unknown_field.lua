-- expect: - ErrorKind::Spec { from: "table", to: "filter", problem: UnknownField { field: "cutof", expected: ["_kind", "cutoff", "cutoff_mod", "resonance"] } }
return synth.scene({
	filter = synth.filter.lowpass({ cutoff = 800, cutof = 900 }),
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
