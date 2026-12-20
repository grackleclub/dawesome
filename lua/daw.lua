-- The language: every constructor, as the global `daw`.

local fail = ...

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
	chord = require("daw.chord"),
	envelope = require("daw.envelope"),
	filter = require("daw.filter"),
	input = require("daw.input"),
	instrument = require("daw.instrument"),
	key = require("daw.key"),
	lfo = require("daw.lfo"),
	log = require("daw.log") --[[@as daw.log]],
	osc = require("daw.osc"),
	output = require("daw.output"),
	scale = require("daw.scale"),
	scene = require("daw.scene"),
	sequence = require("daw.sequence"),
	slope = require("daw.slope"),
	system = require("daw.system"),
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

-- How a key writes a tonic between letters: `{ spelled = daw.sharp }` is C♯, not D♭.
---@class daw.Sharp
daw.sharp = setmetatable({}, { kind = "sharp", at = "built in" })
---@class daw.Flat
daw.flat = setmetatable({}, { kind = "flat", at = "built in" })

-- Scale degree `n` of whatever key plays it, as a one-tone chord:
-- `lead:note(daw.degree(3))` is the 3rd of its sequence's key.
---@type fun(n: integer): daw.UnboundChord
daw.degree = getmetatable(daw.chord).degree

-- Every 12-tone note name: `daw.note.D4` is 62, `daw.note.Eb4` 63.
-- The names of `daw.system.tone_12`, read when first used.
---@type table<string, integer>
daw.note = setmetatable({}, {
	__index = function(_, name)
		return require("daw.stock")("system.tone_12", "daw.note").note[name]
	end,
})

-- A distance in tones of the system rather than scale degrees: a grid's
-- `offset = daw.tones(5)` keeps rows a 4th apart in any key.
---@class daw.Tones
---@field tones integer

---@param n integer tones; one is a semitone in 12-tone
---@return daw.Tones
function daw.tones(n)
	if type(n) ~= "number" or n ~= math.floor(n) then
		fail("tones_not_whole")
	end
	return setmetatable({ tones = n }, { kind = "tones", at = require("daw.site")() })
end

return daw
