-- expect: 5 ErrorKind::UnknownField { field: "depth_hz", expected: ["wave", "rate", "depth"] }
local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.wave.sine, synth.wave.saw },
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
