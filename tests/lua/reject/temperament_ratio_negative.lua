-- expect: 2 ErrorKind::OutOfRange { value: -2.0, bound: "above 0" }
local flipped = daw.temperament({ ratios = { 1, -2 } })
return daw.scene({
	tuning = daw.tuning({ temperament = flipped, reference = { note = 69, hz = 440 } }),
})
