-- expect: keyboard.layout plays note 60 on '=', which keyboard.layout.octave_up also binds
-- expect-variant: ErrorKind::KeyConflict { what: "layout.octave_up", key: '=', note: 60 }
return synth.scene({
	input = {
		synth.input.keyboard({
			layout = { notes = { ["="] = 60 }, octave_up = { "=" }, octave_down = {}, help = {} },
		}),
	},
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
