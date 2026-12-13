-- expect: note made at {file}:7: `note` is 200; must be 0 to 127
-- expect-variant: Error::OutOfRange { field: "note", value: 200.0, .. }
local a = synth.instrument({})
return synth.scene({
	play = {
		synth.sequence({
			steps = { a:note(60), a:note(200) },
		}),
	},
})
