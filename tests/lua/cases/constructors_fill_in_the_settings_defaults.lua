local lead = daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.sine, daw.wave.square },
		slopes = { daw.slope.exponential(2) },
		position_mod = daw.lfo(),
	}),
})
local keys = daw.input.keyboard()
keys:connect(lead)
return daw.scene({
	input = { keys },
	play = { daw.sequence({ chain = { { lead:note(60), daw.rest, daw.rest } } }) },
	effects = { daw.filter.bell({ cutoff = 800 }) },
})
