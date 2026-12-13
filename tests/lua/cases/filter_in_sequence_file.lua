local sequence = synth.sequence
local instrument = synth.instrument
local filter = synth.filter
return synth.scene({
	bpm = 60,
	filter = filter.highpass({ cutoff = 200 }),
	play = { sequence({
		steps = { instrument({}):note(69) },
	}) },
})
