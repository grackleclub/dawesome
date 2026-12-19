-- expect: 2 ErrorKind::UnknownField { field: "reference_hz", expected: ["temperament", "reference", "root"] }
local tuning = daw.tuning({
	temperament = daw.temperament.equal_12,
	reference = { note = 69, hz = 440 },
	reference_hz = 432,
})
return daw.scene({ tuning = tuning })
