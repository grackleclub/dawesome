-- expect: 2 KeyboardUnconnected
local keys = synth.input.keyboard({})
return synth.scene({ input = { keys } })
