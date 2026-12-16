-- expect: - ErrorKind::WrongKind { expected: "input", got: "envelope", at: "input_wrong_kind.lua:3" }
return synth.scene({
	input = { synth.envelope({}) },
})
