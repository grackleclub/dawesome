-- expect: 2 ErrorKind::UndefinedVariable { name: "loadfile" }
return { loadfile("/etc/passwd") }
