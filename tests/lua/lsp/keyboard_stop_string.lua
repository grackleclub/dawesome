-- expect: assign-type-mismatch
return daw.scene({
	input = { daw.input.keyboard({ stop = "escape" }) },
})
