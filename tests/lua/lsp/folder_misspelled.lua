-- expect: undefined-field
local lead = synth.instrument.laed
return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })
