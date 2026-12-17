-- expect: - ErrorKind::Runtime { message: "chain[1] is a string; a pattern is a list of steps", .. }
local a = synth.instrument({})
local riff = { a:note(60) }
return synth.scene({
	play = { synth.sequence({
		chain = { "riff", riff },
	}) },
})
