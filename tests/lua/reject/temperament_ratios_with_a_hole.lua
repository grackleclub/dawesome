-- expect: 2 ErrorKind::NotAList { key: "4" }
local holed = daw.temperament({ ratios = { 1, 9 / 8, nil, 2 } })
return daw.scene({
	tuning = daw.tuning({ temperament = holed, reference = { note = 69, hz = 440 } }),
})
