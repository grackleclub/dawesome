-- expect: lfo wave is NaN at phase 0; must be finite, -1 to 1
local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { require("waves.sine"), require("waves.saw") },
		position_mod = synth.lfo({
			wave = function()
				return 0 / 0
			end,
			rate = 1,
			depth = 0.3,
		}),
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
