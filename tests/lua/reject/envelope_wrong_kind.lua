-- expect: - ErrorKind::WrongKind { expected: "envelope", got: "keyboard", at: "envelope_wrong_kind.lua:2" }
local keys = synth.input.keyboard({})
local a = synth.instrument({
	envelope = keys,
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
