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
		-- the scroll keys act on the window under the pointer: the log, or
		-- the instrument picker, whose cursor they move
		scroll_up = { "up" }, -- a line
		scroll_down = { "down" }, -- a line
		page_up = { "pageup" },
		page_down = { "pagedown" },
		scroll_top = { "home" }, -- the oldest line
		scroll_end = { "end" }, -- the newest line, following again
		pick = { "enter" }, -- over the picker: play the instrument under its cursor
		scene = { "ctrl-s" }, -- open or close the scene menu, to switch scenes
		-- either may be empty, not both
		quit = { "ctrl-q" }, -- quit after a y/n prompt
		quit_now = { "ctrl-c", "ctrl-d" }, -- quit without asking
		octave_down = { "-", "_" },
		octave_up = { "=", "+" },
		help = { "/", "?" },
	},
	-- offset = 5, -- semitones between rows
	-- note = 69, -- MIDI note of the anchor key
})
