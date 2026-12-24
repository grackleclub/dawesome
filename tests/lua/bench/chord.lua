-- A chord of `voices` notes, one per step, each held far longer than any
-- bench runs, so after the last step every voice sustains and each frame
-- costs the same.
return function(voices)
	local tri = daw.instrument({
		oscillator = daw.osc({ waveforms = { daw.wave.triangle } }),
		voice_count = voices,
	})
	local steps = {}
	for i = 1, voices do
		steps[i] = tri:note(36 + i, { duration = 1e9 })
	end
	local chord = daw.sequence({
		division = 8,
		chain = { steps },
	})
	return daw.scene({
		bpm = 600,
		play = { chord },
		effects = { daw.filter.lowpass({ cutoff = 2000, resonance = 0.3 }) },
	})
end
