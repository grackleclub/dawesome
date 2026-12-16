-- expect: - ErrorKind::UnknownKey { key: "ctrl-tab" }
return synth.scene({
	input = { synth.input.keyboard({ quit_now = { "ctrl-tab" } }) },
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
