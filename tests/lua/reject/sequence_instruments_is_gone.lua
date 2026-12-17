-- expect: 3 ErrorKind::Fault { fault: SequenceFieldGone { field: Instruments }, .. }
return synth.scene({
	play = { synth.sequence({ instruments = { a = synth.instrument({}) } }) },
})
