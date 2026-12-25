-- expect: - ErrorKind::Spec { from: "table", to: "filter", problem: Cutoff { hz: 0.0 } }
return daw.scene({
	effects = { daw.filter.lowpass({ cutoff = 0 }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
