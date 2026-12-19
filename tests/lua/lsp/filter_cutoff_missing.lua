-- expect: missing-fields
return daw.scene({
	filter = daw.filter.lowpass({ resonance = 0.2 }),
})
