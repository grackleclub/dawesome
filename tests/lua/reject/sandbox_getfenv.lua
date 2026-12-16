-- expect: 4 ErrorKind::Runtime { message: "undefined variable 'getfenv'", traceback: [] }
-- either one reaches the full globals from a sandboxed function
---@diagnostic disable-next-line: deprecated
return { getfenv(print) }
