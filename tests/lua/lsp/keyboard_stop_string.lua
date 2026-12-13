-- expect: assign-type-mismatch
return synth.scene({
	input = { synth.input.keyboard({ stop = "escape" }) },
})
