-- expect: 2 KeyboardUnconnected
local keys = daw.input.keyboard({})
return daw.scene({ input = { keys } })
