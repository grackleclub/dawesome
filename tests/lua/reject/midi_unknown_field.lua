-- expect: 2 ErrorKind::UnknownField { field: "port", expected: ["device", "channel"] }
local pads = synth.input.midi({ port = "auto" })
return synth.scene({ input = { pads } })
