local instrument = synth.instrument
local a = instrument({
	oscillator = synth.osc({
		waveforms = {
			function(phase)
				return 2 * phase - 1
			end,
		},
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
