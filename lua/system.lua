-- A system is how many tones a period has and how musicians name them.
-- The naming itself lives in stock files: system/tone_12.lua.

local fail = ...

local construct = require("daw.construct")
local whole = require("daw.vet").whole

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

---@class daw.System
---@field tones integer tones per period: 12 in 12-tone
---@field note table<string, integer> every note name: `note.D4` is 62
---@field spell fun(degree: integer?, tone: integer): string the chart spelling of `tone` above a root, as scale degree `degree`: "♯4"
---@field letters? string[] the letter on each tone; "" between letters
---@field accidentals? table<string, { offset: integer, char: string, ascii: string }> each mark by name: `sharp`, `flat`, `double_sharp`, `double_flat`
---@field intervals? { name: string, degrees: string[], extension?: string }[] each tone above a root, the octave last
---@field triads? table<string, string[]> chord tones by spelling: `major`, `minor`
---@field inversions? { name: string, bass: integer }[] the chord tone each puts in the bass, as `:over` counts them

---@class daw.system
---@overload fun(opts: daw.System): daw.System
local system = setmetatable({}, {
	__call = function(_, opts)
		local ok = type(opts) == "table"
			and whole(opts.tones)
			and opts.tones >= 1
			and type(opts.note) == "table"
			and type(opts.spell) == "function"
		if not ok then
			fail("system_shape")
		end
		return construct("system", site(), opts, {})
	end,
})

return system
