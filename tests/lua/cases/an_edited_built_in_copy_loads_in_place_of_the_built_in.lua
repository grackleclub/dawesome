assert(synth.wave.edited, "the edited copy")
return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
