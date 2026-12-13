-- expect: device made at {file}:2: device name is empty; it must be the name the device reports
local pads = synth.input.midi({ device = synth.input.midi.device({ name = "" }) })
return synth.scene({ input = { pads } })
