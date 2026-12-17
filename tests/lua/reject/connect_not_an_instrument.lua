-- expect: 3 ErrorKind::Fault { fault: ConnectNotAnInstrument, traceback: [] }
local keys = synth.input.keyboard({})
keys:connect(synth.envelope({}))
return synth.scene({ input = { keys } })
