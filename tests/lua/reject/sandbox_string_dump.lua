-- expect: 2 ErrorKind::Runtime { message: "attempt to call field 'dump' (a nil value)", traceback: [] }
return { string.dump(print) }
