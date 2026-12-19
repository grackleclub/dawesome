local a = daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.sine, daw.wave.saw },
		position_mod = daw.lfo({ wave = daw.wave.sine, rate = 0.5, depth = 0.3 }),
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
