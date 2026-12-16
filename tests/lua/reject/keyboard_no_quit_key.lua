-- expect: - ErrorKind::NoQuitKey
return synth.scene({
	input = { synth.input.keyboard({ quit = {}, quit_now = {} }) },
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
