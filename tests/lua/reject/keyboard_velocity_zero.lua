-- expect: 3 ErrorKind::OutOfRange { value: 0.0, bound: "1 to 127" }
return synth.scene({
	input = { synth.input.keyboard({ velocity = 0 }) },
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
