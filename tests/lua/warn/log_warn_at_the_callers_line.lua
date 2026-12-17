-- expect: 2 Log { severity: Warn, message: "cutoff" }
synth.log.warn("cutoff", { hz = 800 })
return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
