-- expect: 2 ErrorKind::OutOfRange { value: 2.0, bound: "0 to 1" }
local swell = daw.envelope({ sustain = 2 })
local pad = daw.instrument({ name = "pad", envelope = swell })
return daw.scene({
	play = {
		daw.sequence({
			steps = { pad:note(60) },
		}),
	},
})
