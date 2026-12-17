-- expect: 3 ErrorKind::Fault { fault: SequenceUnknownField { field: "bpm" }, .. }
return synth.scene({
	play = { synth.sequence({ bpm = 90 }) },
})
