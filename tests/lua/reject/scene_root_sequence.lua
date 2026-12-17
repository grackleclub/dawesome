-- expect: - ErrorKind::RootKind { got: "sequence", at: "scene_root_sequence.lua" }
return synth.sequence({ steps = {} })
