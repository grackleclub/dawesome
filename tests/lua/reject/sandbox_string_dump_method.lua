-- expect: 4 ErrorKind::Runtime { message: "attempt to call method 'dump' (a nil value)", traceback: [] }
-- every string reaches the string library through its metatable
---@diagnostic disable-next-line: param-type-mismatch
return { (""):dump() }
