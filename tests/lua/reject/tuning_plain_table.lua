-- expect: - ErrorKind::PlainTable { expected: "tuning" }
return daw.scene({
	tuning = { temperament = daw.temperament.equal_12, reference = { note = 69, hz = 440 } },
})
