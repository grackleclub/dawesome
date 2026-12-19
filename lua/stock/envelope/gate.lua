-- A gate: full level while a note is held, silent once it ends, its
-- clicks smoothed off.

return daw.envelope({
	attack = 1, -- ms; 0 keeps a click
	decay = 0, -- ms
	sustain = 1, -- 0 to 1
	release = 1, -- ms; 0 keeps a click
	-- attack_curve = daw.slope.linear,
	-- decay_curve = daw.slope.linear,
	-- release_curve = daw.slope.linear,
})
