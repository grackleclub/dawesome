-- expect: 2 ErrorKind::SlopeUncalled { index: 1 }
local a = daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.sine, daw.wave.saw },
		slopes = { daw.slope.exponential },
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
