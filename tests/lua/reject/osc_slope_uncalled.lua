-- expect: 2 ErrorKind::SlopeUncalled { index: 1 }
local a = synth.instrument({
	oscillator = synth.osc({
		waveforms = { synth.wave.sine, synth.wave.saw },
		slopes = { synth.slope.exponential },
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
