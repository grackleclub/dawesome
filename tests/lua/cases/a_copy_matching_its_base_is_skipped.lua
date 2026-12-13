assert(not synth.wave.stale, "a copy matching its base loaded")
return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
