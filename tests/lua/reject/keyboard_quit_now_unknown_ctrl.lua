-- expect: - ErrorKind::UnknownKey { key: "ctrl-tab" }
return daw.scene({
	input = { daw.input.keyboard({ quit_now = { "ctrl-tab" } }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
