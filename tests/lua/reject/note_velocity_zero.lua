-- expect: note made at {file}:4: `velocity` is 0; must be 1 to 127
local lead = synth.instrument({})
return synth.scene({
	play = { synth.sequence({ steps = { lead:notes({ 60, 64 }, { velocity = 0 }) } }) },
})
