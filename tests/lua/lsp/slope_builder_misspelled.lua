-- expect: undefined-field
local lead = daw.instrument({ envelope = daw.envelope({ attack_curve = daw.slope.exponental(2) }) })
return daw.scene({ play = { daw.sequence({ steps = { lead:note(60) } }) } })
