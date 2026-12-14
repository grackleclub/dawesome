-- expect: {file}:2: midi: unknown field
local pads = synth.input.midi({ port = "auto" })
return synth.scene({ input = { pads } })
