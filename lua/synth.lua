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
-- A name with no file is an error listing the names there are. `synth custom`
-- writes each file's own field into synth's definitions folder.
---@class synth.custom
---@field devices synth.custom.devices
---@field instruments synth.custom.instruments
---@field keyboards synth.custom.keyboards
---@field tunings synth.custom.tunings
---@field patterns synth.custom.patterns
---@field effects synth.custom.effects

---@class synth.custom.devices
---@field [string] synth.Device

---@class synth.custom.instruments
---@field [string] any

---@class synth.custom.keyboards
---@field [string] any

---@class synth.custom.tunings
---@field [string] any

---@class synth.custom.patterns
---@field [string] any

---@class synth.custom.effects
---@field [string] any

-- A step that starts no note.
---@class synth.Rest
synth.rest = setmetatable({}, { kind = "rest", at = "built in" })

return synth
