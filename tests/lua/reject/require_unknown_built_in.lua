-- expect: - ErrorKind::NoBuiltIn { name: "synth.nope" }
return require("synth.nope")
