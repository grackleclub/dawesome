-- expect: undefined-field
return synth.scene({
	play = {
		synth.sequence({
			steps = { synth.instrument({ envelope = synth.envelop({ sustain = 0.5 }) }):note(60) },
		}),
	},
})
