-- expect: undefined-field
local lead = synth.instruments.lead
return synth.scene({ play = { synth.sequence({ steps = { lead:nte(60) } }) } })
