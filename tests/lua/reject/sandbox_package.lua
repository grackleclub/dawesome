-- expect: 2 ErrorKind::Runtime { message: "undefined variable 'package'", traceback: [] }
return { package.loadlib("libc.so.6", "system") }
