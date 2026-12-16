-- expect: - ErrorKind::PlainTable { expected: "device" }
local pads = synth.input.midi({ device = { name = "KeyStep" } })
return synth.scene({ input = { pads } })
