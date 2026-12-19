-- expect: assign-type-mismatch
return daw.scene({
	play = {
		daw.sequence({
			steps = { daw.instrument({ envelope = daw.envelope({ sustain = "loud" }) }):note(60) },
		}),
	},
})
