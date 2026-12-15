-- synth/filter.lua sits beside this file, but the language is the binary's
assert(not synth.filter.shadowed, "the built-in, never the file")

return synth.scene({
	play = { synth.sequence({ steps = { synth.instrument({}):note(60) } }) },
})
