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
	log = require("synth.log") --[[@as synth.log]],
}

-- What a scene reports while it builds, with optional fields:
-- `synth.log.info("cutoff", { hz = 800 })`. `info` is what a user would
-- expect to see; `debug` the inner workings, shown by `synth check -v`.
-- Every level goes to the log; `warn` and `error` fail `synth check`.
-- `print` is `info`.
---@class synth.log
---@field debug fun(message: string, fields?: table<string, any>)
---@field info fun(message: string, fields?: table<string, any>)
---@field warn fun(message: string, fields?: table<string, any>)
---@field error fun(message: string, fields?: table<string, any>)

-- Every file in the custom folder by kind, as `synth.custom.instruments.pluck`.
-- A name with no file is an error listing the names there are. Each kind's
-- fields are the files `synth custom` found, written to synth's definitions
-- folder, so a misspelled name is an undefined field.
---@class synth.custom
---@field devices synth.custom.devices
---@field instruments synth.custom.instruments
---@field keyboards synth.custom.keyboards
---@field tunings synth.custom.tunings
---@field patterns synth.custom.patterns
---@field effects synth.custom.effects

---@class synth.custom.devices

---@class synth.custom.instruments

---@class synth.custom.keyboards

---@class synth.custom.tunings

---@class synth.custom.patterns

---@class synth.custom.effects

-- A step that starts no note.
---@class synth.Rest
synth.rest = setmetatable({}, { kind = "rest", at = "built in" })

return synth
