-- run outside the sandbox, where `synth` is not a global
local lib = require("synth")
return { steps = { lib.instrument({}):note(60) } }
