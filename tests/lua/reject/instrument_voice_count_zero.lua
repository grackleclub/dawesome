-- expect: 2 ErrorKind::OutOfRange { value: 0.0, bound: "at least 1" }
local a = synth.instrument({
	voice_count = 0,
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
