-- expect: 2 ErrorKind::Instrument(Wave { frame: 1, frames: 2, phase: 0.5, value: NaN })
local a = daw.instrument({
	oscillator = daw.osc({
		waveforms = {
			daw.wave.sine,
			function(phase)
				return phase < 0.5 and 0 or 0 / 0
			end,
		},
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
