-- expect: - ErrorKind::NoteRange { key: "a", value: 128.0 }
return synth.scene({
	input = {
		synth.input.keyboard({
			layout = {
				notes = { a = 128 },
				stop = { "escape" },
				scope = {},
				scroll_up = {},
				scroll_down = {},
				page_up = {},
				page_down = {},
				scroll_top = {},
				scroll_end = {},
				quit = { "ctrl-q" },
				quit_now = {},
				octave_up = {},
				octave_down = {},
				help = {},
			},
		}),
	},
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
