-- expect: 2 ErrorKind::WrongType { expected: "a whole number", got: "2.5" }
local a = daw.instrument({
	voice_count = 2.5,
})
return daw.scene({
	play = { daw.sequence({ steps = { a:note(60) } }) },
})
