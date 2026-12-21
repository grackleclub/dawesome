return daw.scene({
	input = {
		daw.input.keyboard({
			layout = daw.input.keyboard.grid({
				note = 60,
				template = {
					anchor = "ö",
					rows = { "äöü" },
					shifted = { "ÄÖÜ" },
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
		}),
	},
})
