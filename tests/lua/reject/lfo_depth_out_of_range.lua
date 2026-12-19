-- expect: 5 ErrorKind::OutOfRange { value: 2.0, bound: "0 to 1" }
local a = daw.instrument({
	oscillator = daw.osc({
		waveforms = { daw.wave.sine, daw.wave.saw },
		position_mod = daw.lfo({ depth = 2 }),
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
