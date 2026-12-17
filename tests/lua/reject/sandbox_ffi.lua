-- expect: 3 ErrorKind::UndefinedVariable { name: "ffi" }
---@diagnostic disable-next-line: undefined-global
return { ffi.C }
