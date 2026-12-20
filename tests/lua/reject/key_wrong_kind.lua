-- expect: - ErrorKind::WrongKind { expected: "key", got: "scale", .. }
return daw.scene({ key = daw.scale.ionian })
