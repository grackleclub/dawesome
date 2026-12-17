-- expect: 2 ErrorKind::UndefinedVariable { name: "debug" }
return { debug.getregistry() }
