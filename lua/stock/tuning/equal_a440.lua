-- Concert pitch: 12-tone equal temperament with A4 at 440 Hz.
-- Every key sounds the same, so the root never matters.
return daw.tuning({
	-- temperament/equal_12.lua, built here so the default tuning needs no other file
	temperament = daw.temperament.equal(12),
	reference = { note = 69, hz = 440 }, -- A4 sounds at exactly this
})
