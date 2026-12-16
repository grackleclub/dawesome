-- expect: - ErrorKind::PlainTable { expected: "envelope" }
local a = synth.instrument({
	envelope = { attack = 5 },
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
