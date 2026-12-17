-- expect: 2 MidiUnconnected
local pads = synth.input.midi({ channel = 10 })
return synth.scene({ input = { pads } })
