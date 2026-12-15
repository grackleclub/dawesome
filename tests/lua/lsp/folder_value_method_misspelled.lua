-- expect: undefined-field
local lead = synth.instrument.lead
return synth.scene({ play = { synth.sequence({ steps = { lead:nte(60) } }) } })
