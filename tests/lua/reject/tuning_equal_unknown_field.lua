-- expect: 4 ErrorKind::Runtime { message: "tuning.equal: unknown field 'A4'", traceback: [] }
-- A4 is the old name for reference_hz
return synth.scene({
	tuning = synth.tuning.equal({ A4 = 440 }),
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
