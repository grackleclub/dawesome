local a = daw.instrument({
	envelope = daw.envelope({
		attack = 10,
		attack_curve = function()
			return 1000
		end,
	}),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
