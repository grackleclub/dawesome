local first = daw.input.keyboard({})
first.layout.notes.a = 0
first.layout.stop[1] = "q"
assert(daw.input.keyboard({}).layout.notes.a ~= 0, "layout shared")
assert(daw.input.keyboard({}).layout.stop[1] == "escape", "stop shared")
assert(daw.keyboard.qwerty.stop[1] == "escape", "template edited")

local bass = daw.instrument({})
bass.envelope.attack = 999
assert(daw.instrument({}).envelope.attack ~= 999, "envelope shared")
assert(getmetatable(bass.envelope).kind == "envelope", "stamp lost")
return daw.scene({
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
