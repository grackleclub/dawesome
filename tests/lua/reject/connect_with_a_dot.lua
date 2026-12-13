-- expect: :3: call it on an input with a colon: keys:connect(lead)
local keys = synth.input.keyboard({})
keys.connect(synth.instrument({}))
return synth.scene({ input = { keys } })
