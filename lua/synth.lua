-- The language: every constructor, as the global `synth`.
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
	log = require("synth.log") --[[@as synth.log]],
	-- each file in a folder of SYNTH_HOME, as `synth.waves.sine` is
	-- waves/sine.lua; built by Rust, which knows where SYNTH_HOME is
	instruments = require("synth.instruments"),
	keyboards = require("synth.keyboards"),
	waves = require("synth.waves"),
	tunings = require("synth.tunings"),
	patterns = require("synth.patterns"),
	effects = require("synth.effects"),
	devices = require("synth.devices"),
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
---@field level synth.log.levels

-- The recording level constants, for `log.level` in `settings.lua`.
---@class synth.log.levels
---@field debug synth.log.level.debug
---@field info synth.log.level.info
---@field warn synth.log.level.warn
---@field error synth.log.level.error

---@class synth.log.level.debug
---@class synth.log.level.info
---@class synth.log.level.warn
---@class synth.log.level.error

-- A step that starts no note.
---@class synth.Rest
synth.rest = setmetatable({}, { kind = "rest", at = "built in" })

return synth
