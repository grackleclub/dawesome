-- expect: 2 ErrorKind::TemperamentSteps { count: 1 }
local one = daw.temperament({ ratios = { 1 } })
return daw.scene({
	tuning = daw.tuning({ temperament = one, reference = { note = 69, hz = 440 } }),
})
