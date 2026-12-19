-- expect: - ErrorKind::KeyConflict { what: "layout.quit", key: 'q', note: 74 }
-- q plays a note on qwerty
return daw.scene({
	input = { daw.input.keyboard({ quit = { "q" } }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
