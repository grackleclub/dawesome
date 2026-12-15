local own = synth.instrument({})
local lead = synth.instrument.lead
assert(type(own.note) == "function", "synth.instrument builds")
assert(type(lead.note) == "function", "synth.instrument.lead is instruments/lead.lua")
assert(type(synth.tuning.equal) == "function", "the builder's field wins")
return synth.scene({
	tuning = synth.tuning.a440_12tet,
	play = { synth.sequence({ steps = { own:note(60), lead:note(62) } }) },
})
