-- expect: 3 ErrorKind::Fault { fault: SequenceUnknownField { field: "bpm" }, .. }
return daw.scene({
	play = { daw.sequence({ bpm = 90 }) },
})
