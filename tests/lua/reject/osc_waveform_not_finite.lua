-- expect: waveform is NaN at phase 0; must be finite, -1 to 1
local a = synth.instrument({
	oscillator = synth.osc({ waveforms = {
		function()
			return 0 / 0
		end,
	} }),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
