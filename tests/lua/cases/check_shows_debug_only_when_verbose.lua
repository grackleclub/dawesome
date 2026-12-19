daw.log.info("cutoff", { hz = 800 })
daw.log.debug("table", { size = 2048 })
return daw.scene({
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
