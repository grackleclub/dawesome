-- The voice of a_named_voice.lua beside one that scene never had.
local keys = daw.input.keyboard({})
keys:connect(daw.instrument({ name = "shared" }))
keys:connect(daw.instrument({ name = "other" }))
return daw.scene({ input = { keys } })
