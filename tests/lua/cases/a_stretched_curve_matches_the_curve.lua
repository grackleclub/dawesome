local a = daw.instrument({
	envelope = daw.envelope({
		attack = 2000,
		attack_curve = daw.slope.exponential(3),
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
