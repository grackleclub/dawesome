-- expect: 2 ErrorKind::Instrument(Wave { frame: 0, frames: 1, phase: 0.0, value: NaN })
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
