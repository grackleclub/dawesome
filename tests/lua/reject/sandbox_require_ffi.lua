-- expect: - ErrorKind::NoModule { name: "ffi", tried: [], stock: Some("ffi.lua") }
return require("ffi")
