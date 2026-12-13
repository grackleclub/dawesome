-- every starter `synth custom` writes, in use together
local lead = require("instruments.example")
local keys = require("keyboards.example")
keys:connect(lead)
return synth.scene({
	bpm = 120,
	filter = require("effects.example"),
	input = { keys },
	tuning = require("tunings.example"),
	play = {
		synth.sequence({
			chain = { require("patterns.example")(lead) },
		}),
	},
})
