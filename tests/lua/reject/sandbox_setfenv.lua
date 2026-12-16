-- expect: 4 ErrorKind::UndefinedVariable { name: "setfenv" }
-- either one reaches the full globals from a sandboxed function
---@diagnostic disable-next-line: deprecated
return { setfenv(print, {}) }
