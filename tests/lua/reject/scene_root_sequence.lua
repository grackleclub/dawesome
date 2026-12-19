-- expect: - ErrorKind::RootKind { got: "sequence", at: "scene_root_sequence.lua" }
return daw.sequence({ steps = {} })
