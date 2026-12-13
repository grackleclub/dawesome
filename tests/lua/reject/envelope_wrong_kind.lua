-- expect: play[1].steps[1][1].instrument.envelope: expected an envelope, got a keyboard made at {file}:3
-- expect-variant: Error::WrongKind { what: "play[1].steps[1][1].instrument.envelope", expected: "envelope", got: "keyboard", .. }
local keys = synth.input.keyboard({})
local a = synth.instrument({
	envelope = keys,
})
return synth.scene({
	play = { synth.sequence({ steps = { a:note(60) } }) },
})
