-- `:connect`, shared by every input. Not part of `synth`; the input
-- constructors use it.

local fail = ...

-- An input: plays nothing until connected to an instrument.
---@class synth.Input
local Input = {}

-- Routes this input's notes to `target`. Connecting twice layers both.
---@param target synth.Instrument
function Input:connect(target)
	local meta = getmetatable(self)
	if type(meta) ~= "table" or type(meta.connected) ~= "table" then
		fail("connect_with_dot")
	end
	local kind = type(target) == "table" and getmetatable(target)
	if type(kind) ~= "table" or kind.kind ~= "instrument" then
		fail("connect_not_an_instrument")
	end
	meta.connected[#meta.connected + 1] = target
end

-- Makes `made` an input: its methods, and an empty connection list kept
-- on the metatable, so no option can set it and `pairs` never sees it.
---@param made table
---@return table
local function input(made)
	local meta = getmetatable(made)
	meta.__index = Input
	meta.connected = {}
	return made
end

return input
