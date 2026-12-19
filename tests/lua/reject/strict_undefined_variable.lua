-- expect: 5 ErrorKind::UndefinedVariable { name: "brigth" }
local bright = daw.instrument({})
return daw.scene({
	---@diagnostic disable-next-line: undefined-global
	play = { daw.sequence({ steps = { brigth:note(60) } }) },
})
