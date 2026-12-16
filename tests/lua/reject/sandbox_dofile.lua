-- expect: 2 ErrorKind::Runtime { message: "undefined variable 'dofile'", traceback: [] }
return { dofile("/etc/passwd") }
