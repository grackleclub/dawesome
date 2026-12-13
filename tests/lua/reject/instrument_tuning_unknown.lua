-- expect: instrument made at {file}:2: unknown field `tuning`; expected one of name, oscillator, envelope, voice_count
local lead = synth.instrument({
	tuning = synth.tuning.equal({ reference_hz = 432 }),
})
return synth.scene({
	play = { synth.sequence({ steps = { lead:note(60) } }) },
})
