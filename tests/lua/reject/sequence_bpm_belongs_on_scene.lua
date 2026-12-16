-- expect: - ErrorKind::Runtime { message: "sequence: `bpm` belongs on synth.scene", .. }
return synth.scene({
	play = { synth.sequence({ bpm = 90 }) },
})
