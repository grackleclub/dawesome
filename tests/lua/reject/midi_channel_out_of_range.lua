-- expect: 2 ErrorKind::OutOfRange { value: 17.0, bound: "1 to 16" }
local pads = synth.input.midi({ channel = 17 })
return synth.scene({ input = { pads } })
