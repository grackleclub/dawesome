-- expect: 5 ErrorKind::OutOfRange { value: 2.0, bound: "0 to 1" }
local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.wave.sine, synth.wave.saw },
		position_mod = synth.lfo({ depth = 2 }),
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
