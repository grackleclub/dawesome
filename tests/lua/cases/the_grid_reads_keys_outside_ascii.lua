return synth.scene({
	input = {
		synth.input.keyboard({
			layout = synth.input.keyboard.grid({
				note = 60,
				template = {
					anchor = "ö",
					rows = { "äöü" },
					shifted = { "ÄÖÜ" },
					octave_up = {},
					octave_down = {},
					help = {},
				},
			}),
		}),
	},
})
