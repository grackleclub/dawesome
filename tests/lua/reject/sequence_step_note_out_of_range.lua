-- expect: 6 ErrorKind::OutOfRange { value: 200.0, bound: "0 to 127" }
local a = synth.instrument({})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60), a:note(200) },
		}),
	},
})
