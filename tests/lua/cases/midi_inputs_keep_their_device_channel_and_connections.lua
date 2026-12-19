local a, b = daw.instrument({}), daw.instrument({})
local keys = daw.input.keyboard({})
local lower = daw.input.midi({
	device = daw.input.midi.device({ name = "KeyStep" }),
	channel = 2,
})
local pads = daw.input.midi({ channel = 10 })
local all = daw.input.midi()
keys:connect(a)
lower:connect(b)
pads:connect(a)
pads:connect(b)
all:connect(b)
return daw.scene({ input = { lower, keys, pads, all } })
