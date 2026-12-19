-- expect: 2 ErrorKind::TemperamentRoot { ratio: 2.0 }
local doubled = daw.temperament({ ratios = { 2, 4 } })
return daw.scene({
	tuning = daw.tuning({ temperament = doubled, reference = { note = 69, hz = 440 } }),
})
