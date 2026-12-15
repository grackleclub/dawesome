-- What a bare `synth tui` plays: lead from the keyboard and every MIDI controller.
local lead = synth.instrument.lead

local keys = synth.input.keyboard({
	layout = synth.keyboard.qwerty,
	gate = 400, -- ms; note length when key release is unreported
})
keys:connect(lead)

local midi = synth.input.midi() -- every controller, every channel
midi:connect(lead)

return synth.scene({
	tuning = synth.tuning.a440_12tet,
	input = { keys, midi },
})
