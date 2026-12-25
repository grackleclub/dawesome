-- The default scene with a second instrument, so two voices share a bend
-- into the sum.
local morph, lead = daw.instrument.morph, daw.instrument({ name = "lead" })

local keys = daw.input.keyboard({ layout = daw.keyboard.qwerty })
keys:connect(morph)
keys:connect(lead)

local midi = daw.input.midi()
midi:connect(morph)

return daw.scene({
	input = { keys, midi },
	filter = daw.filter.lowpass({ cutoff = 1000 }),
})
