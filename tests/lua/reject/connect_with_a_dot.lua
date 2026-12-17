-- expect: 3 ErrorKind::Fault { fault: ConnectWithDot, traceback: [] }
local keys = synth.input.keyboard({})
keys.connect(synth.instrument({}))
return synth.scene({ input = { keys } })
