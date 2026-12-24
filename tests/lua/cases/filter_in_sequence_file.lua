local sequence = daw.sequence
local instrument = daw.instrument
local filter = daw.filter
return daw.scene({
	bpm = 60,
	effects = { filter.highpass({ cutoff = 200 }) },
	play = { sequence({
		steps = { instrument({}):note(69) },
	}) },
})
