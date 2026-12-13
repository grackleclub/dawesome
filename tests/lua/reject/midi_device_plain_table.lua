-- expect: input[1].device: expected a device, got a plain table; build it with synth.input.midi.device({ name = … })
local pads = synth.input.midi({ device = { name = "KeyStep" } })
return synth.scene({ input = { pads } })
