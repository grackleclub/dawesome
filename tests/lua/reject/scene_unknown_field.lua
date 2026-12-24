-- expect: - ErrorKind::UnknownField { field: "instruments", expected: ["bpm", "play", "input", "tuning", "effects", "key", "show"] }
return daw.scene({ instruments = {} })
