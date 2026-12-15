-- expect: undefined-field
local lead = synth.instrument({ envelope = synth.envelope({ attack_curve = synth.slope.lineer }) })
return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })
