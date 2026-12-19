-- expect: undefined-field
return daw.scene({
	play = {
		daw.sequence({
			steps = { daw.instrument({ envelope = daw.envelop({ sustain = 0.5 }) }):note(60) },
		}),
	},
})
