-- Every tone of the system: degree n is tone n - 1, so a keyboard
-- or sequence using it plays notes exactly as written.

-- daw.system.tone_12, or its built-in copy in a home without system/,
-- since a scene with no key names its notes by this scale
local tone_12 = require("daw.stock")("system.tone_12", "the chromatic scale's system")

return daw.scale({
	system = tone_12,
	tones = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11 },
})
