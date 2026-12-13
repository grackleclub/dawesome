-- expect: midi made at {file}:2: `channel` is 17; must be 1 to 16
local pads = synth.input.midi({ channel = 17 })
return synth.scene({ input = { pads } })
