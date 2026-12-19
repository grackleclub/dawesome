local a = daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.saw },
		slopes = { daw.slope.linear },
		position = 0.5,
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
