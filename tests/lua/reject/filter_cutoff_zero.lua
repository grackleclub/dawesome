-- expect: - ErrorKind::Spec { from: "table", to: "filter", problem: Cutoff { hz: 0.0 } }
return synth.scene({
	filter = synth.filter.lowpass({ cutoff = 0 }),
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
