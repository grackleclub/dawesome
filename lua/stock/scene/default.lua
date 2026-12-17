-- What a bare `synth tui` plays: morph from the keyboard and every MIDI controller.
local morph = synth.instrument.morph

local keys = synth.input.keyboard({
	layout = synth.keyboard.qwerty,
	gate = 400, -- ms; note length when key release is unreported
})
keys:connect(morph)

local midi = synth.input.midi() -- every controller, every channel
midi:connect(morph)

return synth.scene({
	tuning = synth.tuning.a440_12tet,
	input = { keys, midi },
	filter = synth.filter.lowpass({
		cutoff = 1000,
	}),
})
