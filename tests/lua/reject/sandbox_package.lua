-- expect: 2 ErrorKind::UndefinedVariable { name: "package" }
return { package.loadlib("libc.so.6", "system") }
