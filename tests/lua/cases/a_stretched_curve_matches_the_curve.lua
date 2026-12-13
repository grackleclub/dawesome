local a = synth.instrument({
	envelope = synth.envelope({
		attack = 2000,
		attack_curve = synth.slope.exponential(3),
	}),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
