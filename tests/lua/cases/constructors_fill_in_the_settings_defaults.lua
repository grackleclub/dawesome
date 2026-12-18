local lead = synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.wave.sine, synth.wave.square },
		slopes = { synth.slope.exponential(2) },
		position_mod = synth.lfo(),
	}),
})
local keys = synth.input.keyboard()
keys:connect(lead)
return synth.scene({
	input = { keys },
	play = { synth.sequence({ chain = { { lead:note(60), synth.rest, synth.rest } } }) },
	filter = synth.filter.bell({ cutoff = 800 }),
})
