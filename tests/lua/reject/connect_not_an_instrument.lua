-- expect: 3 ErrorKind::Fault { fault: ConnectNotAnInstrument, traceback: [] }
local keys = daw.input.keyboard({})
keys:connect(daw.envelope({}))
return daw.scene({ input = { keys } })
