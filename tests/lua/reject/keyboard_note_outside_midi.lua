-- expect: - ErrorKind::NoteRange { key: "a", value: 128.0 }
return synth.scene({
	input = {
		synth.input.keyboard({
			layout = { notes = { a = 128 }, octave_up = {}, octave_down = {}, help = {} },
		}),
	},
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
