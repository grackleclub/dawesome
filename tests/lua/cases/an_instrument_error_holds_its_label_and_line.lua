local swell = daw.envelope({ sustain = 2 })
local pad = daw.instrument({ name = "pad", envelope = swell })
return daw.scene({
	play = { daw.sequence({ steps = { pad:note(60) } }) },
})
