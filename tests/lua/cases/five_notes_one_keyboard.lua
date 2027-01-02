-- One instrument that sets its own voice count, played by one keyboard.
local voice = daw.instrument({ voice_count = 5 })
local keys = daw.input.keyboard({})
keys:connect(voice)
return daw.scene({ input = { keys } })
