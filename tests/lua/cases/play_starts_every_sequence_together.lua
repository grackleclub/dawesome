local a = synth.instrument({})
local b = synth.instrument({})
return synth.scene({
	bpm = 60,
	play = {
		synth.sequence({ steps = { a:note(60), a:note(62) } }),
		synth.sequence({ division = 2, steps = { b:note(48) } }),
	},
})
