-- expect: note made at {file}:4: unknown field `duraton`; expected one of instrument, note, duration, velocity
local lead = synth.instrument({})
return synth.scene({
	play = { synth.sequence({ steps = { lead:note(60, { duraton = 2 }) } }) },
})
