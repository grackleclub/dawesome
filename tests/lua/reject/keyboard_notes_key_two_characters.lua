-- expect: - ErrorKind::NoteKey { key: "ab" }
-- a key event carries one character, so "ab" could never be pressed
return synth.scene({
	input = {
		synth.input.keyboard({
			layout = {
				notes = { ab = 60 },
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
