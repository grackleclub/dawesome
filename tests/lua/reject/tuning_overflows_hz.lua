-- expect: - ErrorKind::TuningHz { note: 0, hz: 0.0 }
-- each note a step of 1e30, so the lowest notes fall to 0 Hz
local tuning = daw.tuning({
	temperament = daw.temperament.equal(1, 1e30),
	reference = { note = 69, hz = 440 },
})
return daw.scene({ tuning = tuning })
