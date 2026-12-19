-- expect: - ErrorKind::Fault { fault: StepNotAStep { chain: None, step: 1, got: "daw.instrument", .. }, .. }
local a = daw.instrument({})
return daw.scene({
	play = { daw.sequence({ steps = { a } }) },
})
