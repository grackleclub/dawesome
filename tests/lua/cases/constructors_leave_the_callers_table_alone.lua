-- a scene reusing one options table must not find defaults written into it
local opts = { attack = 5 }
local first = daw.envelope(opts)
assert(opts.release == nil, "defaults leaked into the caller's table")
assert(first ~= opts, "returned the caller's table")
local a = daw.instrument({
	envelope = first,
})
return daw.scene({
	play = { daw.sequence({ steps = { a:note(60) } }) },
})
