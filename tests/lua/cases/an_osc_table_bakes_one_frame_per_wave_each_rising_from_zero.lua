local a = daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.sine, daw.wave.saw, daw.wave.square },
		slopes = { daw.slope.exponential(3) },
		position = 0.25,
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
