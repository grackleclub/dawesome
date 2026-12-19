-- expect: - ErrorKind::WrongKind { expected: "envelope", got: "keyboard", at: "envelope_wrong_kind.lua:2" }
local keys = daw.input.keyboard({})
local a = daw.instrument({
	envelope = keys,
})
return daw.scene({
	play = { daw.sequence({ steps = { a:note(60) } }) },
})
