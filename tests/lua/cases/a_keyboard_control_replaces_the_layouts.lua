local scene = synth.scene({
	input = { synth.input.keyboard({ layout = synth.keyboard.qwerty, octave_up = { "]" } }) },
})
-- the shared layout is copied, not changed
assert(synth.keyboard.qwerty.octave_up[1] == "=")
return scene
