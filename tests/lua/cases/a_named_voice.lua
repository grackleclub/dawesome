-- One voice the test names, so the scene after a switch can share it.
local shared = daw.instrument({ name = "shared" })
local keys = daw.input.keyboard({})
keys:connect(shared)
return daw.scene({ input = { keys } })
