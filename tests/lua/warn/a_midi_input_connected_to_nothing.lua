-- expect: 2 MidiUnconnected
local pads = daw.input.midi({ channel = 10 })
return daw.scene({ input = { pads } })
