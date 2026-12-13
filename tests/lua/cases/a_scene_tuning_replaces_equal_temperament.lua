return synth.scene({
	tuning = synth.tuning.equal({ reference_hz = 432, tones = 19 }),
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
