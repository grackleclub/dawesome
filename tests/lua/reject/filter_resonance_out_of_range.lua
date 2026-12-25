-- expect: - ErrorKind::Spec { from: "table", to: "filter", problem: Resonance { value: 1.5 } }
return daw.scene({
	effects = { daw.filter.lowpass({ cutoff = 800, resonance = 1.5 }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
