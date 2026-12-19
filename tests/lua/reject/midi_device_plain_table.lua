-- expect: - ErrorKind::PlainTable { expected: "device" }
local pads = daw.input.midi({ device = { name = "KeyStep" } })
return daw.scene({ input = { pads } })
