-- expect: param-type-mismatch
local keys = daw.input.keyboard({})
keys:connect("lead")
return daw.scene({ input = { keys } })
