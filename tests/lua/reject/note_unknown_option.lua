-- expect: 4 ErrorKind::UnknownField { field: "duraton", expected: ["instrument", "note", "duration", "velocity"] }
local lead = synth.instrument({})
return synth.scene({
	play = { synth.sequence({ steps = { lead:note(60, { duraton = 2 }) } }) },
})
