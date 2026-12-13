-- every starter `synth custom` writes, in use together
local lead = require("instruments.example")
return synth.scene({
	bpm = 120,
	filter = require("effects.example"),
	input = { keyboard = require("keyboards.example") },
	tuning = require("tunings.example"),
	play = {
		synth.sequence({
			chain = { require("patterns.example")(lead) },
		}),
	},
})
