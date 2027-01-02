-- Two sources share one named voice, then a filter whose kind is two words.
local bass = daw.instrument({ name = "bass" })

local keys = daw.input.keyboard({})
keys:connect(bass)

local midi = daw.input.midi()
midi:connect(bass)

return daw.scene({
	input = { keys, midi },
	filter = daw.filter.low_shelf({ cutoff = 200, gain = -3 }),
})
