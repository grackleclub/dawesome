-- expect: 2 ErrorKind::WrongType { expected: "a daw.osc({…})", got: "a function" }
local a = daw.instrument({
	oscillator = daw.wave.saw,
})
return daw.scene({
	play = { daw.sequence({ steps = { a:note(60) } }) },
})
