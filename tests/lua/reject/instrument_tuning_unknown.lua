-- expect: 2 ErrorKind::UnknownField { field: "tuning", expected: ["name", "oscillator", "envelope", "voice_count"] }
local lead = daw.instrument({
	tuning = daw.tuning.equal({ reference_hz = 432 }),
})
return daw.scene({
	play = { daw.sequence({ steps = { lead:note(60) } }) },
})
