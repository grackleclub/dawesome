-- expect: 3 ErrorKind::Fault { fault: SequenceSceneField { field: "bpm" }, .. }
return synth.scene({
	play = { synth.sequence({ bpm = 90 }) },
})
