-- expect: - ErrorKind::NoteKey { key: "ab" }
-- a key event carries one character, so "ab" could never be pressed
return daw.scene({
	input = {
		daw.input.keyboard({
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
				scene = {},
				menu_up = {},
				menu_down = {},
				menu_pick = {},
				menu_close = {},
				quit = { "ctrl-q" },
				quit_now = {},
				octave_up = {},
				octave_down = {},
				help = {},
			},
		}),
	},
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
