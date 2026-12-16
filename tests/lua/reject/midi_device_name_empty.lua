-- expect: 2 ErrorKind::DeviceName
local pads = synth.input.midi({ device = synth.input.midi.device({ name = "" }) })
return synth.scene({ input = { pads } })
