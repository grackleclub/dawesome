-- expect: - ErrorKind::NoteKey { key: "ab" }
-- a key event carries one character, so "ab" could never be pressed
return synth.scene({
	input = {
		synth.input.keyboard({
			layout = { notes = { ab = 60 }, octave_up = {}, octave_down = {}, help = {} },
		}),
	},
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
