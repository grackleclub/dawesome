-- expect: - ErrorKind::KeyConflict { what: "layout.octave_up", key: '=', note: 60 }
return synth.scene({
	input = {
		synth.input.keyboard({
			layout = { notes = { ["="] = 60 }, octave_up = { "=" }, octave_down = {}, help = {} },
		}),
	},
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
