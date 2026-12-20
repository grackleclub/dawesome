-- What a bare `dawesome tui` plays: morph from the keyboard and every MIDI controller.
local morph = daw.instrument.morph

-- C major from C4: the keyboard plays only its notes, and views spell them
local key = daw.scale.ionian:on(daw.note.C4)

local keys = daw.input.keyboard({
	layout = daw.keyboard.qwerty,
	key = key, -- in key; omit it to play every note, as pressed
	gate = 400, -- ms; note length when key release is unreported
})
keys:connect(morph)

local midi = daw.input.midi({
	layout = daw.layout.piano,
	key = nil, -- as pressed; with daw.layout.white_keys, `key = key` plays the white keys in key
}) -- every controller, every channel
midi:connect(morph)

return daw.scene({
	tuning = daw.tuning.equal_a440,
	key = key,
	input = { keys, midi },
	filter = daw.filter.lowpass({
		cutoff = 1000,
	}),
})
