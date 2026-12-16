-- expect: - ErrorKind::Spec { from: "table", to: "filter", problem: Resonance { value: 1.5 } }
return synth.scene({
	filter = synth.filter.lowpass({ cutoff = 800, resonance = 1.5 }),
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
