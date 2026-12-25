-- The keyboard plays a voice; the MIDI input beside it is connected to nothing.
local voice = daw.instrument({})

local keys = daw.input.keyboard({})
keys:connect(voice)

local pads = daw.input.midi({})

return daw.scene({ input = { keys, pads } })
