-- expect: 2 ErrorKind::Instrument(Wave { frame: 0, frames: 1, phase: 0.0, value: NaN })
local a = daw.instrument({
	oscillator = daw.osc({ waveforms = {
		function()
			return 0 / 0
		end,
	} }),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
