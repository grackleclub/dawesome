-- expect: envelope.attack_curve returned NaN at t = 0; must be a number from 0 to 1
local a = synth.instrument({
	envelope = synth.envelope({
		attack_curve = function(t)
			return t / t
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
