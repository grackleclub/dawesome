-- Concert pitch: 12-tone equal temperament with A4 at 440 Hz.
-- Every key sounds the same, so the root never matters.

return daw.tuning({
	temperament = daw.temperament.equal_12,
	reference = { note = 69, hz = 440 }, -- A4 sounds at exactly this
})
