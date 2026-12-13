-- expect: build 2 midi is connected to nothing, so its notes play nothing; route them with pads:connect(instrument)
local pads = synth.input.midi({ channel = 10 })
return synth.scene({ input = { pads } })
