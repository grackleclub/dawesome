-- expect: input lists 2 keyboards; a scene plays from one
-- expect-variant: ErrorKind::Keyboards { count: 2 }
return synth.scene({
	input = { synth.input.keyboard({}), synth.input.keyboard({}) },
})
