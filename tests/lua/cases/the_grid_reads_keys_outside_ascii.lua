return synth.scene({
	input = {
		synth.input.keyboard({
			layout = synth.input.keyboard.grid({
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
