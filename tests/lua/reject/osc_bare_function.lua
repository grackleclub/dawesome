-- expect: 2 ErrorKind::WrongType { expected: "a synth.osc({…})", got: "a function" }
local a = synth.instrument({
	oscillator = synth.wave.saw,
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
