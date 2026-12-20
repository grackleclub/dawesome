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
		}),
	},
})
