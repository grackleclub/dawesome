-- expect: 3 ErrorKind::FrequencyDepth { problem: "needs `depth_hz` or `depth_octaves`" }
return daw.scene({
	effects = { daw.filter.lowpass({ cutoff = 800, cutoff_mod = daw.lfo({ rate = 1 }) }) },
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
