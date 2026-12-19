local a = daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.saw },
		position_mod = daw.lfo({}),
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
