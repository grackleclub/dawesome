-- expect: - ErrorKind::Keyboards { count: 2 }
return synth.scene({
	input = { synth.input.keyboard({}), synth.input.keyboard({}) },
})
