-- expect: - ErrorKind::KeyConflict { what: "layout.octave_up", key: '=', note: 60 }
return daw.scene({
	input = {
		daw.input.keyboard({
			layout = {
				notes = { ["="] = 60 },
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
				octave_up = { "=" },
				octave_down = {},
				help = {},
			},
		}),
	},
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
