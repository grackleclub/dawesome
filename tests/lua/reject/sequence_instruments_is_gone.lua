-- expect: - ErrorKind::Runtime { message: "sequence: no `instruments`; each note names its instrument: lead:note(60)", .. }
return synth.scene({
	play = { synth.sequence({ instruments = { a = synth.instrument({}) } }) },
})
