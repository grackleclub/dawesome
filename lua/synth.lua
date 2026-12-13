-- library root, can be overridden
---@class synth
local synth = {
	envelope = require("synth.envelope"),
	filter = require("synth.filter"),
	instrument = require("synth.instrument"),
	input = require("synth.input"),
	lfo = require("synth.lfo"),
	osc = require("synth.osc"),
	output = require("synth.output"),
	scene = require("synth.scene"),
	sequence = require("synth.sequence"),
	slope = require("synth.slope"),
	tuning = require("synth.tuning"),
	wave = require("synth.wave"),
	-- built by Rust, which knows where the custom folder is
	custom = require("synth.custom") --[[@as synth.custom]],
}

-- Every file in the custom folder by kind, as `synth.custom.instruments.pluck`.
-- A name with no file is an error listing the names there are.
---@class synth.custom
---@field devices table<string, synth.Device>
---@field instruments table<string, any>
---@field keyboards table<string, any>
---@field tunings table<string, any>
---@field patterns table<string, any>
---@field effects table<string, any>

-- A step that starts no note.
---@class synth.Rest
synth.rest = setmetatable({}, { kind = "rest", at = "built in" })

return synth
