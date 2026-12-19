-- expect: 3 ErrorKind::OutOfRange { value: 1.5, bound: "0 to 1" }
local a = daw.instrument({
	envelope = daw.envelope({ sustain = 1.5 }),
})
return daw.scene({
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
