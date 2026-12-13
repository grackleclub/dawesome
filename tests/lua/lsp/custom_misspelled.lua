-- expect: undefined-field
local lead = synth.custom.instruments.laed
return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })
