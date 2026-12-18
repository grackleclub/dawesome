-- A gate: full level while a note is held, silent once it ends, its
-- clicks smoothed off.

return synth.envelope({
	attack = 1, -- ms; 0 keeps a click
	decay = 0, -- ms
	sustain = 1, -- 0 to 1
	release = 1, -- ms; 0 keeps a click
	-- attack_curve = synth.slope.linear,
	-- decay_curve = synth.slope.linear,
	-- release_curve = synth.slope.linear,
})
