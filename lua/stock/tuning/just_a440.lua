-- 5-limit just intonation, pure in whatever key is playing: with no
-- root set, ratios count from the tonic of the key each note was played
-- in, so a modulation re-centers the tuning on the new tonic.
return daw.tuning({
	temperament = daw.temperament.just_12,
	reference = { note = 69, hz = 440 }, -- A4 sounds at exactly this
	-- root = 60, -- fix ratio 1/1 on C instead; other keys then show their commas
})
