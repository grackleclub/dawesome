-- expect: - ErrorKind::UnknownField { field: "instruments", expected: ["bpm", "play", "input", "tuning", "filter", "key", "show"] }
return daw.scene({ instruments = {} })
