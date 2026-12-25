-- The ways the TUI's graph shows a tapped node, listed by value:
-- `{ daw.monitor.peak, daw.monitor.oscilloscope }`.
---@class daw.monitor
---@field peak daw.monitor.peak a level bar
---@field peak_history daw.monitor.peak_history the peak over time, in the clip color where it clipped
---@field oscilloscope daw.monitor.oscilloscope the wave, held still on its pitch
---@field spectrum daw.monitor.spectrum amplitude by frequency
---@field tuner daw.monitor.tuner the nearest note, and its Hz
local monitor = {}

-- matched by identity
for _, name in ipairs({ "oscilloscope", "spectrum", "peak", "peak_history", "tuner" }) do
	monitor[name] = setmetatable({}, { constant = "daw.monitor." .. name })
end

---@class daw.monitor.peak
---@class daw.monitor.peak_history
---@class daw.monitor.oscilloscope
---@class daw.monitor.spectrum
---@class daw.monitor.tuner

---@alias daw.Monitor daw.monitor.peak|daw.monitor.peak_history|daw.monitor.oscilloscope|daw.monitor.spectrum|daw.monitor.tuner

return monitor
