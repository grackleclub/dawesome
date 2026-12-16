-- expect: 5 ErrorKind::UndefinedVariable { name: "brigth" }
local bright = synth.instrument({})
return synth.scene({
	---@diagnostic disable-next-line: undefined-global
	play = { synth.sequence({ steps = { brigth:note(60) } }) },
})
