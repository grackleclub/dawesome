assert(require("synth.extra").extra, "synth.extra from the custom folder")
return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
