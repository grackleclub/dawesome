-- expect: - ErrorKind::Fault { fault: StepKey { chain: None, step: 2, key: "note", .. }, .. }
local a = synth.instrument({})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60), { note = 62 } } }) },
})
