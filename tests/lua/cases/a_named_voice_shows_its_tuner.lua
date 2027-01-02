-- The voice of a_named_voice.lua, here with its own monitors at start.
local shared = daw.instrument({ name = "shared" })
local keys = daw.input.keyboard({})
keys:connect(shared)
return daw.scene({ input = { keys }, show = { [shared] = { daw.monitor.tuner } } })
