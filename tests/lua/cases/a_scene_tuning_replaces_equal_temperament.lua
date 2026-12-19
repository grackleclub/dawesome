return daw.scene({
	tuning = daw.tuning.equal({ reference_hz = 432, tones = 19 }),
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
