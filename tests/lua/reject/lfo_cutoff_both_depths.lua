-- expect: 6 ErrorKind::FrequencyDepth { problem: "give `depth_hz` or `depth_octaves`, not both" }
return daw.scene({
	effects = {
		daw.filter.lowpass({
			cutoff = 800,
			cutoff_mod = daw.lfo({ rate = 1, depth_hz = 200, depth_octaves = 1 }),
		}),
	},
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
