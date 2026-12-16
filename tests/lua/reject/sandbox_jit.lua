-- expect: 3 ErrorKind::Runtime { message: "undefined variable 'jit'", traceback: [] }
---@diagnostic disable-next-line: undefined-global
return { jit.off() }
