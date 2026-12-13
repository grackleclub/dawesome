-- expect: midi made at {file}:2: unknown field
local pads = synth.input.midi({ port = "auto" })
return synth.scene({ input = { pads } })
