synth.log.info("cutoff", { hz = 800 })
synth.log.debug("table", { size = 2048 })
return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
