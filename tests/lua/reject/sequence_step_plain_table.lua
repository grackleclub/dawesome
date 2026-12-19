-- expect: - ErrorKind::Fault { fault: StepKey { chain: None, step: 2, key: "note", .. }, .. }
local a = daw.instrument({})
return daw.scene({
	play = { daw.sequence({ steps = { a:note(60), { note = 62 } } }) },
})
