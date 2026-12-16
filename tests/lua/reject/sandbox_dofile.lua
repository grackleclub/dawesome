-- expect: 2 ErrorKind::UndefinedVariable { name: "dofile" }
return { dofile("/etc/passwd") }
