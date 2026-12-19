local function lick() end
local loop = { n = 1 }
loop.self = loop
daw.log.info("fields", {
	fn = lick,
	native = print,
	lead = daw.instrument({}),
	low = daw.filter.lowpass({ cutoff = 800 }),
	rest = daw.rest,
	level = daw.log.level.warn,
	co = coroutine.create(lick),
	nan = 0 / 0,
	nested = { inner = { fn = lick, n = 1 } },
	list = { lick, 2 },
	loop = loop,
})
return daw.scene({
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
