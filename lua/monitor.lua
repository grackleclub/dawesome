-- The ways the TUI's graph shows a tapped node, listed by value:
-- `{ daw.monitor.peak, daw.monitor.oscilloscope }`.
---@class daw.monitor
---@field peak daw.monitor.peak a level bar
---@field oscilloscope daw.monitor.oscilloscope the wave, held still on its pitch
---@field spectrum daw.monitor.spectrum amplitude by frequency
---@field tuner daw.monitor.tuner the nearest note, and its Hz
local monitor = {}

-- matched by identity
for _, name in ipairs({ "oscilloscope", "spectrum", "peak", "tuner" }) do
	monitor[name] = setmetatable({}, { constant = "daw.monitor." .. name })
end

---@class daw.monitor.peak
---@class daw.monitor.oscilloscope
---@class daw.monitor.spectrum
---@class daw.monitor.tuner

---@alias daw.Monitor daw.monitor.peak|daw.monitor.oscilloscope|daw.monitor.spectrum|daw.monitor.tuner

return monitor
