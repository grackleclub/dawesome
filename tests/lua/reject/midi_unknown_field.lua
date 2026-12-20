-- expect: 2 ErrorKind::UnknownField { field: "port", expected: ["device", "channel", "layout", "key"] }
local pads = daw.input.midi({ port = "auto" })
return daw.scene({ input = { pads } })
