-- expect: - ErrorKind::UnknownField { field: "instruments", expected: ["bpm", "play", "input", "tuning", "filter", "key"] }
return daw.scene({ instruments = {} })
