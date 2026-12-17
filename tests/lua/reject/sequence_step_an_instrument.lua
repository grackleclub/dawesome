-- expect: - ErrorKind::Fault { fault: StepNotAStep { chain: None, step: 1, got: "synth.instrument", .. }, .. }
local a = synth.instrument({})
return synth.scene({
	play = { synth.sequence({ steps = { a } }) },
})
