-- The scene a bare `synth tui` plays. Its sound is instruments/lead.lua.
local lead = synth.custom.instruments.lead

local keys = synth.input.keyboard({
	layout = synth.input.keyboard.qwerty, -- see also: input/keyboard.lua
	gate = 400, -- ms; note length when key release is unreported
})
keys:connect(lead)

local midi = synth.input.midi() -- first controller found, every channel
midi:connect(lead)

return synth.scene({
	tuning = synth.tuning.equal({
		reference_hz = 440,
		reference_note = 69,
		tones = 12,
	}),
	input = { keys, midi },
})
