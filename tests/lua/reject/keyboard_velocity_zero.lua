-- expect: {file}:4: keyboard: `velocity` is 0; must be 1 to 127
-- expect-variant: ErrorKind::OutOfRange { field: "velocity", value: 0.0, .. }
return synth.scene({
	input = { synth.input.keyboard({ velocity = 0 }) },
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
