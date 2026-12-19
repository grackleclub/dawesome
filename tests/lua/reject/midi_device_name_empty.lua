-- expect: 2 ErrorKind::DeviceName
local pads = daw.input.midi({ device = daw.input.midi.device({ name = "" }) })
return daw.scene({ input = { pads } })
