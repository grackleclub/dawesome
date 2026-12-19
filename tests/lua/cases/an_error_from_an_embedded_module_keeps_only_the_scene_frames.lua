return daw.scene({
	input = { daw.input.keyboard({ layout = daw.input.keyboard.grid({ offest = 7 }) }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
