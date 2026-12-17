-- expect: 6 ErrorKind::Fault { fault: GridRowLength { row: 1 }, traceback: [] }
-- derived rows cannot mismatch; a template written by hand still can
return synth.scene({
	input = {
		synth.input.keyboard({
			layout = synth.input.keyboard.grid({
				template = { anchor = "a", rows = { "asdfghjkl" }, shifted = { "ASD" } },
			}),
		}),
	},
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
