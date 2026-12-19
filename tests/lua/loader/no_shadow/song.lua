-- daw/filter.lua sits beside this file, but the language is the binary's
assert(not daw.filter.shadowed, "the built-in, never the file")

return daw.scene({
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
