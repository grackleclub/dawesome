-- expect: 2 ErrorKind::UnknownField { field: "tuning", expected: ["name", "oscillator", "envelope", "voice_count"] }
local lead = daw.instrument({
	tuning = daw.tuning.just_a440,
})
return daw.scene({
	play = { daw.sequence({ steps = { lead:note(60) } }) },
})
