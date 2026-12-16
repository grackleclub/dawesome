-- expect: 2 Log { severity: Info, message: "cutoff\t800" }
print("cutoff", 800)
return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
