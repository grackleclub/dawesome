-- expect: - ErrorKind::WrongKind { expected: "instrument", got: "envelope", at: "note_instrument_wrong_kind.lua:4" }
local lead = daw.instrument({})
local note = lead:note(60)
note.instrument = daw.envelope({})
return daw.scene({ play = { daw.sequence({ steps = { note } }) } })
