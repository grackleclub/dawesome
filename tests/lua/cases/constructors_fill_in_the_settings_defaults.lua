local lead = synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.wave.sine, synth.wave.square },
		position_mod = synth.lfo(),
	}),
})
return synth.scene({
	play = { synth.sequence({ chain = { { lead:note(60), synth.rest, synth.rest } } }) },
	filter = synth.filter.bell({ cutoff = 800 }),
})
