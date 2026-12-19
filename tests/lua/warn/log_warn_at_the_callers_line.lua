-- expect: 2 Log { severity: Warn, message: "cutoff" }
daw.log.warn("cutoff", { hz = 800 })
return daw.scene({
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
