-- A keyboard layout. A scene plays it with
--   daw.input.keyboard({ layout = daw.keyboard.colemak })
return daw.input.keyboard.grid({
	template = {
		name = "colemak",
		anchor = "a",
		rows = { "zxcvbkm,.", "arstdhneio", "qwfpgjluy;", "1234567890" },
		shifted = { "ZXCVBKM<>", "ARSTDHNEIO", "QWFPGJLUY:", "!@#$%^&*()" },
		stop = { "escape" }, -- silence everything; must not be empty
		scope = { "tab" }, -- move the scope to the next channel, mix, or stream
		-- the scroll keys act on the window under the pointer, for now the log
		scroll_up = { "up" }, -- a line
		scroll_down = { "down" }, -- a line
		page_up = { "pageup" },
		page_down = { "pagedown" },
		scroll_top = { "home" }, -- the oldest line
		scroll_end = { "end" }, -- the newest line, following again
		-- either may be empty, not both
		quit = { "ctrl-q" }, -- quit after a y/n prompt
		quit_now = { "ctrl-c", "ctrl-d" }, -- quit without asking
		octave_down = { "-", "_" },
		octave_up = { "=", "+" },
		help = { "/", "?" },
	},
	offset = daw.tones(5), -- a 4th between rows, as a bass's strings
	-- note = 69, -- MIDI note of the anchor key when the keyboard has no key
})
