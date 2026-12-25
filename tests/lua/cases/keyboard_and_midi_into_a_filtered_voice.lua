-- Every kind of node the graph draws: a keyboard and a MIDI input into one
-- voice, then a filter.
local voice = daw.instrument({ name = "voice" })

local keys = daw.input.keyboard({})
keys:connect(voice)

local midi = daw.input.midi()
midi:connect(voice)

return daw.scene({
	input = { keys, midi },
	filter = daw.filter.lowpass({ cutoff = 1000 }),
})
