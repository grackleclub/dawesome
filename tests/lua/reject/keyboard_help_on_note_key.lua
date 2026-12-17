-- expect: - ErrorKind::KeyConflict { what: "layout.help", key: 'q', note: 74 }
-- q plays a note on qwerty
return synth.scene({
	input = { synth.input.keyboard({ help = { "q" } }) },
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
