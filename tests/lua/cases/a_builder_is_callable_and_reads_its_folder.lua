local own = daw.instrument({})
local lead = daw.instrument.lead
assert(type(own.note) == "function", "daw.instrument builds")
assert(type(lead.note) == "function", "daw.instrument.lead is instrument/lead.lua")
assert(type(daw.tuning.equal) == "function", "the builder's field wins")
return daw.scene({
	tuning = daw.tuning.a440_12tet,
	play = { daw.sequence({ steps = { own:note(60), lead:note(62) } }) },
})
