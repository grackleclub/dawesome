-- What a bare `synth tui` plays: lead from the keyboard and every MIDI controller.
local lead = synth.instruments.lead

local keys = synth.input.keyboard({
	layout = synth.keyboards.qwerty,
	gate = 400, -- ms; note length when key release is unreported
})
keys:connect(lead)

local midi = synth.input.midi() -- every controller, every channel
midi:connect(lead)

return synth.scene({
	tuning = synth.tunings.a440_12tet,
	input = { keys, midi },
})
