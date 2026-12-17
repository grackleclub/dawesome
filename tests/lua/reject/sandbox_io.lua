-- expect: 2 ErrorKind::UndefinedVariable { name: "io" }
return { io.popen("id") }
