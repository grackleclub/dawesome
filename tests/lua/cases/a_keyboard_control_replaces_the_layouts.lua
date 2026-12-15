local scene = synth.scene({
	input = { synth.input.keyboard({ layout = synth.keyboards.qwerty, octave_up = { "]" } }) },
})
-- the shared layout is copied, not changed
assert(synth.keyboards.qwerty.octave_up[1] == "=")
return scene
