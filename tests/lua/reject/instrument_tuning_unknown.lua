-- expect: 2 ErrorKind::UnknownField { field: "tuning", expected: ["name", "oscillator", "envelope", "voice_count"] }
local lead = synth.instrument({
	tuning = synth.tuning.equal({ reference_hz = 432 }),
})
return synth.scene({
	play = { synth.sequence({ steps = { lead:note(60) } }) },
})
