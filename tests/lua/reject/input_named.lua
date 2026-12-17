-- expect: - ErrorKind::NotAList { key: "keyboard" }
return synth.scene({
	input = { keyboard = synth.input.keyboard({}) },
})
