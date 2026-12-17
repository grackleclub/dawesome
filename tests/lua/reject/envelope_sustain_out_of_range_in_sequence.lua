-- expect: 2 ErrorKind::OutOfRange { value: 2.0, bound: "0 to 1" }
local swell = synth.envelope({ sustain = 2 })
local pad = synth.instrument({ name = "pad", envelope = swell })
return synth.scene({
	play = {
		synth.sequence({
			steps = { pad:note(60) },
		}),
	},
})
