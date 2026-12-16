-- expect: 2 ErrorKind::WrongType { expected: "a table", got: "a string" }
local pads = synth.input.midi({ device = "KeyStep" })
return synth.scene({ input = { pads } })
