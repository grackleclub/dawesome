-- expect: 3 ErrorKind::Fault { fault: NoteWithDot, traceback: [] }
local lead = synth.instrument({})
local wrong = lead.note(60)
return synth.scene({ play = { synth.sequence({ steps = { wrong } }) } })
