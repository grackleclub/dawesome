-- expect: - ErrorKind::TuningCall { note: 0, .. }
return daw.scene({
	tuning = function()
		return "a"
	end,
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
