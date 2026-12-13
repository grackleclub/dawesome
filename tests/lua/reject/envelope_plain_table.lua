-- expect: envelope: expected an envelope, got a plain table; build it with synth.envelope({…})
local a = synth.instrument({
	envelope = { attack = 5 },
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
