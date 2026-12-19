-- expect: 4 ErrorKind::Fault { fault: TuningUnknownField { field: "A4" }, traceback: [] }
-- A4 is the old name for reference_hz
return daw.scene({
	tuning = daw.tuning.equal({ A4 = 440 }),
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
