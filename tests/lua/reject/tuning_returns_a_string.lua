-- expect: tuning must return Hz for note 0:
-- expect-variant: ErrorKind::TuningCall { note: 0, .. }
return synth.scene({
	tuning = function()
		return "a"
	end,
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
