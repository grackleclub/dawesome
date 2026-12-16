-- expect: 2 ErrorKind::Runtime { message: "undefined variable 'loadfile'", traceback: [] }
return { loadfile("/etc/passwd") }
