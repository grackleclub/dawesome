-- expect: instrument `pad` ({file}:3): envelope: `sustain` is 2; must be 0 to 1
-- expect-variant: ErrorKind::OutOfRange { field: "sustain", value: 2.0, .. }
local swell = synth.envelope({ sustain = 2 })
local pad = synth.instrument({ name = "pad", envelope = swell })
return synth.scene({
	play = {
		synth.sequence({
			steps = { pad:note(60) },
		}),
	},
})
