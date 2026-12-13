-- expect: envelope made at {file}:4: `sustain` is 1.5; must be 0 to 1
-- expect-variant: Error::OutOfRange { field: "sustain", .. }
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
