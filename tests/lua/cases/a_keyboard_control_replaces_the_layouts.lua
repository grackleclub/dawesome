local scene = synth.scene({
	input = { synth.input.keyboard({ layout = require("keyboards.qwerty"), octave_up = { "]" } }) },
})
-- the shared layout is copied, not changed
assert(require("keyboards.qwerty").octave_up[1] == "=")
return scene
