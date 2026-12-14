-- expect: log(warn) 2 cutoff hz=800
synth.log.warn("cutoff", { hz = 800 })
return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
