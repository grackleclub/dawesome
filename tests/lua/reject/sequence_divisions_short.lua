-- expect: - ErrorKind::MissingField
-- a sequence table built by hand, with no division for its one step
local lead = daw.instrument({})
local short = setmetatable(
	{ division = 4, steps = { { lead:note(60) } }, divisions = {}, chain = 0, loop = 1 },
	{ kind = "sequence", at = "short" }
)
return daw.scene({ play = { short } })
