-- expect: envelope.release_curve must return a number from 0 to 1, got string
local a = synth.instrument({
	envelope = synth.envelope({
		release_curve = function()
			return "slowly"
		end,
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
