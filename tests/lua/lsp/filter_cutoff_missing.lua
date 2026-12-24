-- expect: missing-fields
return daw.scene({
	effects = { daw.filter.lowpass({ resonance = 0.2 }) },
})
