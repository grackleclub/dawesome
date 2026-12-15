-- expect: oscillator must be a synth.osc({…}), got a function
local a = synth.instrument({
	oscillator = synth.waves.saw,
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
