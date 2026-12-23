-- expect: 4 ErrorKind::UnknownField { field: "duraton", expected: ["instrument", "note", "duration", "velocity", "root"] }
local lead = daw.instrument({})
return daw.scene({
	play = { daw.sequence({ steps = { lead:note(60, { duraton = 2 }) } }) },
})
