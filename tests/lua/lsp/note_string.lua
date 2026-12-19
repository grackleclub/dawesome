-- expect: param-type-mismatch
local lead = daw.instrument({})
return daw.scene({
	play = { daw.sequence({ steps = { lead:note("A4") } }) },
})
