-- expect: assign-type-mismatch
return daw.scene({
	play = { daw.instrument({}) },
})
