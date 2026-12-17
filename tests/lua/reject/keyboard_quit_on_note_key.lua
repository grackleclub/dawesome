-- expect: - ErrorKind::KeyConflict { what: "quit", key: 'q', note: 74 }
-- q plays a note on qwerty
return synth.scene({
	input = { synth.input.keyboard({ quit = { "q" } }) },
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
