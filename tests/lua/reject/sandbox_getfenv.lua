-- expect: 4 ErrorKind::UndefinedVariable { name: "getfenv" }
-- either one reaches the full globals from a sandboxed function
---@diagnostic disable-next-line: deprecated
return { getfenv(print) }
