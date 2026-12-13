-- expect: {file}:2: device: device name is empty; it must be the name the device reports
local pads = synth.input.midi({ device = synth.input.midi.device({ name = "" }) })
return synth.scene({ input = { pads } })
