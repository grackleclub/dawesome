-- expect: 2 ErrorKind::Runtime { message: "undefined variable 'debug'", traceback: [] }
return { debug.getregistry() }
