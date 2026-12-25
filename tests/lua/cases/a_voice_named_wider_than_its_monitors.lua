-- The name, not the monitors, sets the voice's width, so cutting the name
-- narrows the graph.
local voice = daw.instrument({ name = "a name wider than its monitors" })
local keys = daw.input.keyboard({})
keys:connect(voice)
return daw.scene({ input = { keys } })
