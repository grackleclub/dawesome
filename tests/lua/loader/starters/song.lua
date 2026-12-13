-- every starter `synth custom` writes, in use together
local lead = synth.custom.instruments.lead
local keys = synth.custom.keyboards.qwerty
keys:connect(lead)
return synth.scene({
	bpm = 120,
	filter = synth.custom.effects.lowpass,
	input = { keys },
	tuning = synth.custom.tunings.a440_12tet,
	play = {
		synth.sequence({
			chain = { synth.custom.patterns.lick(lead) },
		}),
	},
})
