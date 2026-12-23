-- expect: 2 ErrorKind::OutOfRange { value: 0.0, bound: "above 0" }
local tuning = daw.tuning({
	temperament = daw.temperament.equal_12,
	reference = { note = 69, hz = 0 },
})
return daw.scene({ tuning = tuning })
