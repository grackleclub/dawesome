-- expect: - ErrorKind::Runtime { message: "step 1: a step is a note, a chord, synth.rest, or a list of these; got a synth.instrument", .. }
local a = synth.instrument({})
return synth.scene({
	play = { synth.sequence({ steps = { a } }) },
})
