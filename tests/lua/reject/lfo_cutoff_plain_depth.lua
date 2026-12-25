-- expect: 5 ErrorKind::FrequencyDepth { problem: "plain `depth` has no unit on a frequency; use `depth_hz` or `depth_octaves`" }
return daw.scene({
	effects = { daw.filter.lowpass({
		cutoff = 800,
		cutoff_mod = daw.lfo({ rate = 1, depth = 200 }),
	}) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
