local function lick() end
local loop = { n = 1 }
loop.self = loop
synth.log.info("fields", {
	fn = lick,
	native = print,
	lead = synth.instrument({}),
	low = synth.filter.lowpass({ cutoff = 800 }),
	rest = synth.rest,
	level = synth.log.level.warn,
	co = coroutine.create(lick),
	nan = 0 / 0,
	nested = { inner = { fn = lick, n = 1 } },
	list = { lick, 2 },
	loop = loop,
})
return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
