-- expect: input is a list, so `keyboard` names nothing; write input = { a, b }
return synth.scene({
	input = { keyboard = synth.input.keyboard({}) },
})
