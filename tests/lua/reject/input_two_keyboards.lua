-- expect: input lists 2 keyboards; a scene plays from one
-- expect-variant: Error::Keyboards { count: 2 }
return synth.scene({
	input = { synth.input.keyboard({}), synth.input.keyboard({}) },
})
