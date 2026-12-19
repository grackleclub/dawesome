-- expect: 3 ErrorKind::OutOfRange { value: 0.0, bound: "1 to 127" }
return daw.scene({
	input = { daw.input.keyboard({ velocity = 0 }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
