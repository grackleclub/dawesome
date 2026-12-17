-- expect: - ErrorKind::Spec { from: "table", to: "filter", problem: UnknownField { field: "gain", expected: ["_kind", "cutoff", "cutoff_mod", "resonance"] } }
-- gain belongs to the shelf and bell filters
return synth.scene({
	filter = synth.filter.lowpass({ cutoff = 800, gain = 3 }),
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
