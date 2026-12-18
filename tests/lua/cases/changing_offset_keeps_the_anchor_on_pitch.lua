-- a mandolin layout: rows a 5th apart instead of a 4th
local instrument = synth.instrument
local envelope = synth.envelope
local keyboard = synth.input.keyboard
local qwerty = {
	name = "qwerty",
	anchor = "a",
	rows = { "zxcvbnm,.", "asdfghjkl;", "qwertyuiop", "1234567890" },
	shifted = { "ZXCVBNM<>", "ASDFGHJKL:", "QWERTYUIOP", "!@#$%^&*()" },
	stop = { "escape" },
	scope = {},
	scroll_up = {},
	scroll_down = {},
	page_up = {},
	page_down = {},
	scroll_top = {},
	scroll_end = {},
	quit = { "ctrl-q" },
	quit_now = {},
	octave_down = { "-", "_" },
	octave_up = { "=", "+" },
	help = { "/", "?" },
}
local a = instrument({
	oscillator = synth.osc({ waveforms = { synth.wave.triangle } }),
	envelope = envelope({}),
})
return synth.scene({
	input = { keyboard({ layout = keyboard.grid({ template = qwerty, offset = 7 }) }) },
	play = {
		synth.sequence({
			steps = { a:note(60) },
		}),
	},
})
