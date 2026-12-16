-- expect: 3 ErrorKind::UndefinedVariable { name: "jit" }
---@diagnostic disable-next-line: undefined-global
return { jit.off() }
