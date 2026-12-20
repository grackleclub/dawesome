-- expect: 2 ErrorKind::OutOfRange { value: 128.0, bound: "0 to 127" }
return daw.scene({ key = daw.scale.ionian:on(128) })
