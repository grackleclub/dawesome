-- expect: `voice_count` is 0; must be at least 1
local a = synth.instrument({
	voice_count = 0,
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
