-- Concert pitch: 12-tone equal temperament with A4 at 440 Hz.
-- Every key sounds the same, so the root never matters.

-- daw.temperament.equal_12, or its built-in copy in a home without
-- temperament/, since a scene with no tuning plays this one
local equal_12 = require("daw.stock")("temperament.equal_12", "the default tuning's temperament")

return daw.tuning({
	temperament = equal_12,
	reference = { note = 69, hz = 440 }, -- A4 sounds at exactly this
})
