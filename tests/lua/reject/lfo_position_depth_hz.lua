-- expect: 5 ErrorKind::UnknownField { field: "depth_hz", expected: ["wave", "rate", "depth"] }
local a = daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.sine, daw.wave.saw },
		position_mod = daw.lfo({ depth_hz = 200 }),
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
