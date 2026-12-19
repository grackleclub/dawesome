-- expect: undefined-field
local lead = daw.instrument.lead
return daw.scene({ play = { daw.sequence({ steps = { lead:nte(60) } }) } })
