local custom = setmetatable({}, {
	__tostring = function()
		return "custom"
	end,
})
print(custom, nil, true)
daw.log.debug("table", { size = 2048, wave = daw.wave.sine })
daw.log.info("cutoff", { hz = 800 })
daw.log.warn("bright")
daw.log.error("no tuning for this key", { name = "C#", key = 61 })
return daw.scene({
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
