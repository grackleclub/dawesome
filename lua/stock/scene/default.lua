-- What a bare `dawesome tui` plays: morph from the keyboard and every MIDI controller.
local morph = daw.instrument.morph

local keys = daw.input.keyboard({
	layout = daw.keyboard.qwerty,
	gate = 400, -- ms; note length when key release is unreported
})
keys:connect(morph)

local midi = daw.input.midi() -- every controller, every channel
midi:connect(morph)

return daw.scene({
	tuning = daw.tuning.a440_12tet,
	input = { keys, midi },
	filter = daw.filter.lowpass({
		cutoff = 1000,
	}),
})
