-- expect: 2 ErrorKind::WrongType { expected: "a whole number", got: "2.5" }
local a = synth.instrument({
	voice_count = 2.5,
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
