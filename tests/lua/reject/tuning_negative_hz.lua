-- expect: - ErrorKind::TuningHz { note: 69, hz: -440.0 }
return daw.scene({
	tuning = function(note)
		if note == 69 then
			return -440
		end
		return 440
	end,
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
