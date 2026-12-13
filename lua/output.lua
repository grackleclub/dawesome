-- Every medium synth writes, one module each.
---@class synth.output
local output = {
	audio = require("synth.output.audio"),
}

return output
