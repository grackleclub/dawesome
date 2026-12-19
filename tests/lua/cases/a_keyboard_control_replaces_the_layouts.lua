local scene = daw.scene({
	input = { daw.input.keyboard({ layout = daw.keyboard.qwerty, octave_up = { "]" } }) },
})
-- the shared layout is copied, not changed
assert(daw.keyboard.qwerty.octave_up[1] == "=")
return scene
