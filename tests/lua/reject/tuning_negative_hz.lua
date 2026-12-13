-- expect: tuning returned -440 Hz for note 69; must be positive and finite
-- expect-variant: ErrorKind::TuningHz { note: 69, hz: -440.0 }
return synth.scene({
	tuning = function(note)
		if note == 69 then
			return -440
		end
		return 440
	end,
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
