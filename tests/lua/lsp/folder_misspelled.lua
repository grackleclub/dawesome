-- expect: undefined-field
local lead = daw.instrument.laed
return daw.scene({ play = { daw.sequence({ steps = { lead:note(60) } }) } })
