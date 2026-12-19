-- 5-limit just intonation: chords on the root ring pure, and keys
-- further from it expose their commas. With no root set, ratios count
-- from C4 until scenes carry keys; then from the key's tonic.
return daw.tuning({
	temperament = daw.temperament.just_12,
	reference = { note = 69, hz = 440 }, -- A4 sounds at exactly this
	-- root = 62, -- ratio 1/1 on D instead
})
