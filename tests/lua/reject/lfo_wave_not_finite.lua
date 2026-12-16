-- expect: 2 ErrorKind::Instrument(Lfo { phase: 0.0, value: NaN })
local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.wave.sine, synth.wave.saw },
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
