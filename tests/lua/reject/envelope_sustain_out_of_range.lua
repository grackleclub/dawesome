-- expect: 3 ErrorKind::OutOfRange { value: 1.5, bound: "0 to 1" }
local a = synth.instrument({
	envelope = synth.envelope({ sustain = 1.5 }),
})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
