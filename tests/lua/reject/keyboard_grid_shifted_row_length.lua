-- expect: 6 ErrorKind::Fault { fault: GridRowLength { row: 1 }, traceback: [] }
-- derived rows cannot mismatch; a template written by hand still can
return daw.scene({
	input = {
		daw.input.keyboard({
			layout = daw.input.keyboard.grid({
				template = { anchor = "a", rows = { "asdfghjkl" }, shifted = { "ASD" } },
			}),
		}),
	},
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
