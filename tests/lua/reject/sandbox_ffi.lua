-- expect: 3 ErrorKind::Runtime { message: "undefined variable 'ffi'", traceback: [] }
---@diagnostic disable-next-line: undefined-global
return { ffi.C }
