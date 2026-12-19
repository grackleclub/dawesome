-- expect: 2 ErrorKind::OutOfRange { value: 128.0, bound: "0 to 127" }
local tuning = daw.tuning({
	temperament = daw.temperament.equal_12,
	reference = { note = 128, hz = 440 },
})
return daw.scene({ tuning = tuning })
