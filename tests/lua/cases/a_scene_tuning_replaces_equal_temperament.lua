return daw.scene({
	tuning = daw.tuning({
		temperament = daw.temperament.equal(19),
		reference = { note = 69, hz = 432 },
	}),
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
