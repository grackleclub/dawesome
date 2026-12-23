-- expect: 4 ErrorKind::UnknownField { field: "offset", expected: ["layout", "gate", "autorepeat_threshold", "doubletap_threshold", "velocity", "octave", "octave_low", "octave_high", "key"] }
-- the keyboard used to take grid fields directly; they belong to the grid
return daw.scene({
	input = { daw.input.keyboard({ offset = 7 }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
