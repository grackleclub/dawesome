-- expect: instrument `{file}:3` ({file}:4): envelope: `sustain` is 1.5; must be 0 to 1
-- expect-variant: ErrorKind::OutOfRange { field: "sustain", .. }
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
