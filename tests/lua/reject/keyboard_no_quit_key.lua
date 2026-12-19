-- expect: - ErrorKind::NoQuitKey
return daw.scene({
	input = { daw.input.keyboard({ quit = {}, quit_now = {} }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
