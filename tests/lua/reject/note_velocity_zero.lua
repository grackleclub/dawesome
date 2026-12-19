-- expect: 4 ErrorKind::OutOfRange { value: 0.0, bound: "1 to 127" }
local lead = daw.instrument({})
return daw.scene({
	play = { daw.sequence({ steps = { lead:notes({ 60, 64 }, { velocity = 0 }) } }) },
})
