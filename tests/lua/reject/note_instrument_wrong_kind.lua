-- expect: - ErrorKind::WrongKind { expected: "instrument", got: "envelope", at: "note_instrument_wrong_kind.lua:4" }
local lead = synth.instrument({})
local note = lead:note(60)
note.instrument = synth.envelope({})
return synth.scene({ play = { synth.sequence({ steps = { note } }) } })
