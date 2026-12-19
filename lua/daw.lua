-- The language: every constructor, as the global `daw`.

-- `values` with a folder's files behind its own fields: `daw.temperament.equal`
-- is the builder, `daw.temperament.just_12` is temperament/just_12.lua.
---@generic T
---@param values? T
---@param folder table
---@return T
local function files(values, folder)
	values = values or {}
	local meta = getmetatable(values) or {}
	meta.__index = folder
	return setmetatable(values, meta)
end

---@class daw
local daw = {
	envelope = require("daw.envelope"),
	filter = require("daw.filter"),
	input = require("daw.input"),
	instrument = require("daw.instrument"),
	lfo = require("daw.lfo"),
	log = require("daw.log") --[[@as daw.log]],
	osc = require("daw.osc"),
	output = require("daw.output"),
	scene = require("daw.scene"),
	sequence = require("daw.sequence"),
	slope = require("daw.slope"),
	temperament = require("daw.temperament"),
	tuning = require("daw.tuning"),
}

-- every folder of DAWESOME_HOME joins the name it shares: wave/ is daw.wave
for name, folder in pairs(require("daw.folders")) do
	daw[name] = files(daw[name], folder)
end

-- What a scene reports while it builds, with optional fields:
-- `daw.log.info("cutoff", { hz = 800 })`. `info` is what a user would
-- expect to see; `debug` the inner workings, shown by `dawesome check -v`.
-- Every level goes to the log; `warn` and `error` fail `dawesome check`.
-- `print` is `info`.
---@class daw.log
---@field debug fun(message: string, fields?: table<string, any>)
---@field info fun(message: string, fields?: table<string, any>)
---@field warn fun(message: string, fields?: table<string, any>)
---@field error fun(message: string, fields?: table<string, any>)
---@field level daw.log.levels

-- The recording level constants, for `log.level` in `settings.lua`.
---@class daw.log.levels
---@field debug daw.log.level.debug
---@field info daw.log.level.info
---@field warn daw.log.level.warn
---@field error daw.log.level.error

---@class daw.log.level.debug
---@class daw.log.level.info
---@class daw.log.level.warn
---@class daw.log.level.error

-- A step that starts no note.
---@class daw.Rest
daw.rest = setmetatable({}, { kind = "rest", at = "built in" })

return daw
