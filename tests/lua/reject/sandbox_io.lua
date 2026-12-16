-- expect: 2 ErrorKind::Runtime { message: "undefined variable 'io'", traceback: [] }
return { io.popen("id") }
