-- expect: - ErrorKind::Keyboards { count: 2 }
return daw.scene({
	input = { daw.input.keyboard({}), daw.input.keyboard({}) },
})
