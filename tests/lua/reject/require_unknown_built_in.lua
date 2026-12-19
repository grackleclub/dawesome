-- expect: - ErrorKind::NoBuiltIn { name: "daw.nope" }
return require("daw.nope")
