-- run outside the sandbox, where `daw` is not a global
local lib = require("daw")
return { steps = { lib.instrument({}):note(60) } }
