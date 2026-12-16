local a, b = synth.instrument({}), synth.instrument({})
local keys = synth.input.keyboard({})
local lower = synth.input.midi({
	device = synth.input.midi.device({ name = "KeyStep" }),
	channel = 2,
})
local pads = synth.input.midi({ channel = 10 })
local all = synth.input.midi()
keys:connect(a)
lower:connect(b)
pads:connect(a)
pads:connect(b)
all:connect(b)
return synth.scene({ input = { lower, keys, pads, all } })
