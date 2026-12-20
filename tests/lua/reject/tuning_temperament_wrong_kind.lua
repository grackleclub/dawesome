-- expect: - ErrorKind::WrongKind { expected: "temperament", got: "tuning", .. }
return daw.scene({
	tuning = daw.tuning({
		temperament = daw.tuning.equal_a440,
		reference = { note = 69, hz = 440 },
	}),
})
