-- expect: 3 ErrorKind::Runtime { message: "call it on an input with a colon: keys:connect(lead)", traceback: [] }
local keys = synth.input.keyboard({})
keys.connect(synth.instrument({}))
return synth.scene({ input = { keys } })
