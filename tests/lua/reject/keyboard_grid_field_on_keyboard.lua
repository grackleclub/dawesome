-- expect: 4 ErrorKind::UnknownField { field: "offset", expected: ["layout", "gate", "autorepeat_threshold", "doubletap_threshold", "velocity", "octave", "octave_low", "octave_high"] }
-- the keyboard used to take grid fields directly; they belong to the grid
return synth.scene({
	input = { synth.input.keyboard({ offset = 7 }) },
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
