-- expect: 2 ErrorKind::Instrument(Lfo { phase: 0.0, value: NaN })
local a = daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.sine, daw.wave.saw },
		position_mod = daw.lfo({
			wave = function()
				return 0 / 0
			end,
			rate = 1,
			depth = 0.3,
		}),
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
