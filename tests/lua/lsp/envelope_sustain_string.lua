-- expect: assign-type-mismatch
return synth.scene({
	play = {
		synth.sequence({
			steps = { synth.instrument({ envelope = synth.envelope({ sustain = "loud" }) }):note(60) },
		}),
	},
})
