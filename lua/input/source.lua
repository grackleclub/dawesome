-- What every note source shares: `:connect`. Not part of `synth`; the
-- input constructors use it.

-- A note source: plays nothing until connected to an instrument.
---@class synth.Source
local Source = {}

-- Routes this source's notes to `target`. Connecting twice layers both.
---@param target synth.Instrument
function Source:connect(target)
	local meta = getmetatable(self)
	if type(meta) ~= "table" or type(meta.connected) ~= "table" then
		error("call it on an input with a colon: keys:connect(lead)", 2)
	end
	local kind = type(target) == "table" and getmetatable(target)
	if type(kind) ~= "table" or kind.kind ~= "instrument" then
		error("connect takes an instrument: keys:connect(lead)", 2)
	end
	meta.connected[#meta.connected + 1] = target
end

-- Makes `made` a source: its methods, and an empty connection list kept
-- on the metatable, so no option can set it and `pairs` never sees it.
---@param made table
---@return table
local function source(made)
	local meta = getmetatable(made)
	meta.__index = Source
	meta.connected = {}
	return made
end

return source
