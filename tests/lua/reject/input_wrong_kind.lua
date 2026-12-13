-- expect: input[1]: expected an input, got an envelope made at {file}:3
return synth.scene({
	input = { synth.envelope({}) },
})
