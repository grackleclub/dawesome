-- The ways the TUI's tree shows a tapped node. Settings and scenes list them
-- by value: `{ daw.monitor.gain, daw.monitor.oscilloscope }`.
---@class daw.monitor
---@field gain daw.monitor.gain a level bar, two cells wide
---@field oscilloscope daw.monitor.oscilloscope the wave, held still on its pitch
---@field spectrograph daw.monitor.spectrograph amplitude by frequency
---@field tuner daw.monitor.tuner the note it sounds nearest, and its Hz
local monitor = {}

-- each a constant, matched by identity; its metatable names it
for _, name in ipairs({ "oscilloscope", "spectrograph", "gain", "tuner" }) do
	monitor[name] = setmetatable({}, { constant = "daw.monitor." .. name })
end

---@class daw.monitor.gain
---@class daw.monitor.oscilloscope
---@class daw.monitor.spectrograph
---@class daw.monitor.tuner

-- Any one monitor.
---@alias daw.Monitor daw.monitor.gain|daw.monitor.oscilloscope|daw.monitor.spectrograph|daw.monitor.tuner

return monitor
