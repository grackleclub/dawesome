-- expect: param-type-mismatch
local keys = synth.input.keyboard({})
keys:connect("lead")
return synth.scene({ input = { keys } })
