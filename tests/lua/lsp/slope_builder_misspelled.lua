-- expect: undefined-field
local lead = synth.instrument({ envelope = synth.envelope({ attack_curve = synth.slope.exponental(2) }) })
return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })
