-- expect: midi made at {file}:2: `device` must be a table, got a string
local pads = synth.input.midi({ device = "KeyStep" })
return synth.scene({ input = { pads } })
