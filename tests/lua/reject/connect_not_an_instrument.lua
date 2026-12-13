-- expect: :3: connect takes an instrument: keys:connect(lead)
local keys = synth.input.keyboard({})
keys:connect(synth.envelope({}))
return synth.scene({ input = { keys } })
