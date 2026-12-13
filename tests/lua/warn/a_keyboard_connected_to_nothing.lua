-- expect: build 2 keyboard is connected to nothing, so its keys play no notes; route them with keys:connect(instrument)
local keys = synth.input.keyboard({})
return synth.scene({ input = { keys } })
