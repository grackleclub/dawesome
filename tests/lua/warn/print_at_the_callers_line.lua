-- expect: 2 Log { severity: Info, message: "cutoff\t800" }
print("cutoff", 800)
return daw.scene({
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
