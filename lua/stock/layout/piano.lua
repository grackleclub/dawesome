-- A MIDI layout: each key plays its own note, so the input's key changes
-- nothing. A MIDI input with no layout uses it.
--   daw.input.midi({ layout = daw.layout.piano })
return { name = "piano" }
