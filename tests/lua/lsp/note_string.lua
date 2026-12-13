-- expect: param-type-mismatch
local lead = synth.instrument({})
return synth.scene({
	play = { synth.sequence({ steps = { lead:note("A4") } }) },
})
