-- expect: - ErrorKind::WrongKind { expected: "sequence", got: "instrument", at: "scene_play_not_a_sequence.lua:3" }
return synth.scene({
	play = { synth.instrument({}) },
})
