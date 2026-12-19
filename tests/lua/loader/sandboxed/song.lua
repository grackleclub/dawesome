local probe = require("probe")
assert(probe.io == nil and probe.os == nil, "a module reached io or os")
return daw.scene({
	play = { daw.sequence({ steps = { daw.instrument({}):note(60) } }) },
})
