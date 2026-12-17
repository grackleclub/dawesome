-- expect: - ErrorKind::Runtime { message: "step 2: a step is a note, a chord, synth.rest, or a list of these; got a table with `note`", .. }
local a = synth.instrument({})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60), { note = 62 } } }) },
})
