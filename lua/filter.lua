-- Filters for the summed output, as `filter = filter.lowpass({ ... })` at
-- the top of a scene. Rust runs them; these constructors only fill in
-- defaults and tag the kind.
--
--   cutoff     Hz, required
--   resonance  0 (flat) to 1 (rings hard); not on shelves
--   gain       dB; only on bell and shelves
--   cutoff_mod synth.lfo with `depth_hz` or `depth_octaves`; one LFO for
--              the whole filter, free-running from load
--
-- Unknown fields pass through so Rust can name a misspelling.

---@class synth.Filter
---@field cutoff number Hz
---@field resonance? number 0 (flat) to 1 (rings hard); not on shelves
---@field gain? number dB; only on bell and shelves
---@field cutoff_mod? synth.Lfo moves `cutoff` by `depth_hz` or `depth_octaves`

-- built in the loop at the end, so declared here for editors
---@class synth.filter
---@field lowpass fun(opts: synth.Filter): synth.Filter
---@field highpass fun(opts: synth.Filter): synth.Filter
---@field bandpass fun(opts: synth.Filter): synth.Filter
---@field notch fun(opts: synth.Filter): synth.Filter
---@field bell fun(opts: synth.Filter): synth.Filter
---@field low_shelf fun(opts: synth.Filter): synth.Filter
---@field high_shelf fun(opts: synth.Filter): synth.Filter
local filter = {}

-- `file:line` of whoever called the constructor, read by Rust
local site = require("synth.site")

-- the fields each kind takes a default for, from settings.lua
local fields = {
	lowpass = { "resonance" },
	highpass = { "resonance" },
	bandpass = { "resonance" },
	notch = { "resonance" },
	bell = { "resonance", "gain" },
	low_shelf = { "gain" },
	high_shelf = { "gain" },
}

local construct = require("synth.construct")

local function constructor(kind)
	-- `_kind` is the filter type Rust reads; the stamp marks what built the
	-- table, as every constructor's does
	return function(opts)
		local defaults = require("synth.defaults").filter
		local fill = { _kind = kind }
		for _, key in ipairs(fields[kind]) do
			fill[key] = defaults[key]
		end
		return construct("filter", site(), opts, fill)
	end
end

for kind in pairs(fields) do
	filter[kind] = constructor(kind)
end

return filter
