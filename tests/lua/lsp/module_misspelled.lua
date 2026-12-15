-- expect: undefined-field
local lead = require("instruments.lead")
return synth.scene({ play = { synth.sequence({ steps = { lead:nte(60) } }) } })
