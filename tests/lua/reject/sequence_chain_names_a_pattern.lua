-- expect: - ErrorKind::Fault { fault: PatternNotAList { chain: Some(1), got: "string", .. }, .. }
local a = synth.instrument({})
local riff = { a:note(60) }
return synth.scene({
	play = { synth.sequence({
		chain = { "riff", riff },
	}) },
})
