-- expect: 3 ErrorKind::Fault { fault: GridUnknownField { field: "offest" }, traceback: [] }
return synth.scene({
	input = { synth.input.keyboard({ layout = synth.input.keyboard.grid({ offest = 7 }) }) },
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
