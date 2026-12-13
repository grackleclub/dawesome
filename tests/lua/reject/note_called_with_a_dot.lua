-- expect: {file}:3: call it on an instrument with a colon: lead:note(60)
local lead = synth.instrument({})
local wrong = lead.note(60)
return synth.scene({ play = { synth.sequence({ steps = { wrong } }) } })
