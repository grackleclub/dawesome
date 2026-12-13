-- `output.audio`: what the device plays. A fixed choice, as `config.lua`'s
-- `tui.source.stream` takes it; synth knows it by identity.
---@class synth.output.audio
local audio = setmetatable({}, { constant = "synth.output.audio" })

return audio
