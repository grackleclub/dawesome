-- The ways the TUI's graph shows a tapped node, listed by value:
-- `{ daw.monitor.gain, daw.monitor.oscilloscope }`.
---@class daw.monitor
---@field gain daw.monitor.gain a level bar
---@field oscilloscope daw.monitor.oscilloscope the wave, held still on its pitch
---@field spectrograph daw.monitor.spectrograph amplitude by frequency
---@field tuner daw.monitor.tuner the nearest note, and its Hz
local monitor = {}

-- matched by identity
for _, name in ipairs({ "oscilloscope", "spectrograph", "gain", "tuner" }) do
	monitor[name] = setmetatable({}, { constant = "daw.monitor." .. name })
end

---@class daw.monitor.gain
---@class daw.monitor.oscilloscope
---@class daw.monitor.spectrograph
---@class daw.monitor.tuner

---@alias daw.Monitor daw.monitor.gain|daw.monitor.oscilloscope|daw.monitor.spectrograph|daw.monitor.tuner

return monitor
