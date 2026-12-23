-- expect: 2 ErrorKind::WrongType { expected: "a number", got: "a string" }
local named = daw.temperament({ ratios = { 1, "octave" } })
return daw.scene({
	tuning = daw.tuning({ temperament = named, reference = { note = 69, hz = 440 } }),
})
