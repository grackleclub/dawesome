-- expect: - ErrorKind::PlainTable { expected: "envelope" }
local a = daw.instrument({
	envelope = { attack = 5 },
})
return daw.scene({
	play = { daw.sequence({ steps = { a:note(60) } }) },
})
