-- expect: 3 ErrorKind::Runtime { message: "connect takes an instrument: keys:connect(lead)", traceback: [] }
local keys = synth.input.keyboard({})
keys:connect(synth.envelope({}))
return synth.scene({ input = { keys } })
