-- expect: unknown field `depth_hz`; expected one of wave, rate, depth
local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { require("waves.sine"), require("waves.saw") },
		position_mod = synth.lfo({ depth_hz = 200 }),
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
