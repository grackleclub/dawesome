-- An effect written in Lua, called once per sample on the audio thread.
-- One file holds one: effect/echo.lua is `daw.effect.echo`.
--
--   return daw.dsp(function(rate, params)
--   	local last = 0 -- what the effect keeps between samples
--   	return function(x)
--   		last = x + last * params.feedback
--   		return last
--   	end
--   end, { feedback = 0.5 })
--
-- `make(rate, params)` runs once, when the scene loads, and returns the
-- function called per sample. The file runs again in a Lua state of its
-- own for the audio thread, where it sees `math`, `bit` and `daw.dsp`
-- only. The per-sample function must not build a table, a string or a
-- closure: the effect is stopped when it does, when it raises, when it
-- returns anything but a finite number, or when the callback's budget
-- runs out. The output then carries on without it.

local construct = require("daw.construct")

-- `file:line` of whoever called the constructor, read by Rust
local site = require("daw.site")

---@class daw.Dsp

---@param make fun(rate: number, params: table): fun(x: number): number
---@param params? table
---@return daw.Dsp
---@diagnostic disable-next-line: unused-local
return function(make, params)
	return construct("dsp", site(), {}, {})
end
