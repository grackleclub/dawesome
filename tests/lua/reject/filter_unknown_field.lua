-- expect: - ErrorKind::Spec { from: "table", to: "filter", problem: UnknownField { field: "cutof", expected: ["_kind", "cutoff", "cutoff_mod", "resonance"] } }
return daw.scene({
	effects = { daw.filter.lowpass({ cutoff = 800, cutof = 900 }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
