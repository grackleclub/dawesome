local a = daw.instrument({})
local b = daw.instrument({})
return daw.scene({
	bpm = 60,
	play = {
		daw.sequence({ steps = { a:note(60), a:note(62) } }),
		daw.sequence({ division = 2, steps = { b:note(48) } }),
	},
})
