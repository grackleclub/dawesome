-- a mandolin layout: rows a 5th apart instead of a 4th
local instrument = daw.instrument
local envelope = daw.envelope
local keyboard = daw.input.keyboard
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
	scene = {},
	menu_up = {},
	menu_down = {},
	menu_pick = {},
	menu_close = {},
	quit = { "ctrl-q" },
	quit_now = {},
	octave_down = { "-", "_" },
	octave_up = { "=", "+" },
	help = { "/", "?" },
}
local a = instrument({
	oscillator = daw.osc({ waveforms = { daw.wave.triangle } }),
	envelope = envelope({}),
})
return daw.scene({
	input = { keyboard({ layout = keyboard.grid({ template = qwerty, offset = 7 }) }) },
	play = {
		daw.sequence({
			steps = { a:note(60) },
		}),
	},
})
