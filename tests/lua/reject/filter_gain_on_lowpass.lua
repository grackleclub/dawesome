-- expect: - ErrorKind::Spec { from: "table", to: "filter", problem: UnknownField { field: "gain", expected: ["_kind", "cutoff", "cutoff_mod", "resonance"] } }
-- gain belongs to the shelf and bell filters
return daw.scene({
	effects = { daw.filter.lowpass({ cutoff = 800, gain = 3 }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
