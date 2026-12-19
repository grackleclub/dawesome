-- expect: - ErrorKind::Fault { fault: PatternNotAList { chain: Some(1), got: "string", .. }, .. }
local a = daw.instrument({})
local riff = { a:note(60) }
return daw.scene({
	play = { daw.sequence({
		chain = { "riff", riff },
	}) },
})
