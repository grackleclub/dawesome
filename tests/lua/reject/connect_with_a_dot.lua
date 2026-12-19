-- expect: 3 ErrorKind::Fault { fault: ConnectWithDot, traceback: [] }
local keys = daw.input.keyboard({})
keys.connect(daw.instrument({}))
return daw.scene({ input = { keys } })
