local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.wave.saw },
		position_mod = synth.lfo({}),
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
