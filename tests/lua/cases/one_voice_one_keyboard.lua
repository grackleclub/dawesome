-- One line of graph: nothing lies below the keyboard or its voice.
local voice = daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(voice)
return daw.scene({ input = { keys } })
