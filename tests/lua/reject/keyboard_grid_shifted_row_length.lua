-- expect: 6 ErrorKind::Runtime { message: "keyboard.grid: template row 1 and its shifted form differ in length", traceback: [] }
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
