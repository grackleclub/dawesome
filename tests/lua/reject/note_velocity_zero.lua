-- expect: 4 ErrorKind::OutOfRange { value: 0.0, bound: "1 to 127" }
local lead = synth.instrument({})
return synth.scene({
	play = { synth.sequence({ steps = { lead:notes({ 60, 64 }, { velocity = 0 }) } }) },
})
