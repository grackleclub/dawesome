-- expect: 2 ErrorKind::UndefinedVariable { name: "os" }
return { os.execute("id") }
