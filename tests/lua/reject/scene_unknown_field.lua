-- expect: - ErrorKind::UnknownField { field: "instruments", expected: ["bpm", "play", "input", "tuning", "filter"] }
return synth.scene({ instruments = {} })
