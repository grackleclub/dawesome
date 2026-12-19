-- expect: 2 ErrorKind::WrongType { expected: "a table", got: "a string" }
local pads = daw.input.midi({ device = "KeyStep" })
return daw.scene({ input = { pads } })
