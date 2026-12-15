local custom = setmetatable({}, {
	__tostring = function()
		return "custom"
	end,
})
print(custom, nil, true)
synth.log.debug("table", { size = 2048, wave = require("waves.sine") })
synth.log.info("cutoff", { hz = 800 })
synth.log.warn("bright")
synth.log.error("no tuning for this key", { name = "C#", key = 61 })
return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
