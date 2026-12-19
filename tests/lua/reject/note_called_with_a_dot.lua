-- expect: 3 ErrorKind::Fault { fault: NoteWithDot, traceback: [] }
local lead = daw.instrument({})
local wrong = lead.note(60)
return daw.scene({ play = { daw.sequence({ steps = { wrong } }) } })
