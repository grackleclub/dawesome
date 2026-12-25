-- One voice from the keyboard through a lowpass that names its cutoff and its resonance.
local voice = daw.instrument({})

local keys = daw.input.keyboard({})
keys:connect(voice)

return daw.scene({
	input = { keys },
	filter = daw.filter.lowpass({ cutoff = 1000, resonance = 0 }),
})
