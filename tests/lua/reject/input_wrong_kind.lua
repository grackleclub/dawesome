-- expect: input[1]: expected a keyboard, got an envelope made at {file}:3
return synth.scene({
	input = { synth.envelope({}) },
})
