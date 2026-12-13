-- `input.audio`: the output device's own input. A fixed choice, as
-- `config.lua`'s `tui.source.stream` takes it; synth knows it by identity.
---@class synth.input.audio
local audio = setmetatable({}, { constant = "synth.input.audio" })

return audio
