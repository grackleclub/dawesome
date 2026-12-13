-- every starter `synth custom` writes, in use together
local lead = synth.custom.instruments.example
local keys = synth.custom.keyboards.example
keys:connect(lead)
return synth.scene({
	bpm = 120,
	filter = synth.custom.effects.example,
	input = { keys },
	tuning = synth.custom.tunings.example,
	play = {
		synth.sequence({
			chain = { synth.custom.patterns.example(lead) },
		}),
	},
})
