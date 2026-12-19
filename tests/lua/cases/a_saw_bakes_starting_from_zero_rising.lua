local instrument = daw.instrument
local a = instrument({
	oscillator = daw.osc({
		waveforms = {
			function(phase)
				return 2 * phase - 1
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
