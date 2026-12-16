-- expect: 2 ErrorKind::Runtime { message: "undefined variable 'os'", traceback: [] }
return { os.execute("id") }
