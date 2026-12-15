-- The language: every constructor, as the global `synth`.

-- `values` with a folder's files behind its own fields: `synth.tuning.equal`
-- is the builder, `synth.tuning.a440_12tet` is tunings/a440_12tet.lua.
---@generic T
---@param values T
---@param folder table
---@return T
local function files(values, folder)
	local meta = getmetatable(values) or {}
	meta.__index = folder
	return setmetatable(values, meta)
end

---@class synth
local synth = {
	envelope = require("synth.envelope"),
	filter = require("synth.filter"),
	instrument = files(require("synth.instrument"), require("synth.folder.instruments")),
	input = require("synth.input"),
	lfo = require("synth.lfo"),
	osc = require("synth.osc"),
	output = require("synth.output"),
	scene = require("synth.scene"),
	sequence = require("synth.sequence"),
	slope = files(require("synth.slope"), require("synth.folder.slopes")),
	tuning = files(require("synth.tuning"), require("synth.folder.tunings")),
	log = require("synth.log") --[[@as synth.log]],
	-- each file in a folder of SYNTH_HOME, as `synth.wave.sine` is
	-- waves/sine.lua; built by Rust, which knows where SYNTH_HOME is
	keyboard = require("synth.folder.keyboards"),
	wave = require("synth.folder.waves"),
	pattern = require("synth.folder.patterns"),
	effect = require("synth.folder.effects"),
	device = require("synth.folder.devices"),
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
