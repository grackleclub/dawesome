-- expect: play[1].steps[1][1].instrument: expected an instrument, got an envelope made at {file}:4
local lead = synth.instrument({})
local note = lead:note(60)
note.instrument = synth.envelope({})
return synth.scene({ play = { synth.sequence({ steps = { note } }) } })
