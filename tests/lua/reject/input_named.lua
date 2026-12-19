-- expect: - ErrorKind::NotAList { key: "keyboard" }
return daw.scene({
	input = { keyboard = daw.input.keyboard({}) },
})
