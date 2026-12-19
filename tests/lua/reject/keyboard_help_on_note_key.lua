-- expect: - ErrorKind::KeyConflict { what: "layout.help", key: 'q', note: 74 }
-- q plays a note on qwerty
return daw.scene({
	input = { daw.input.keyboard({ help = { "q" } }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
