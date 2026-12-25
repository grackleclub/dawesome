-- The default theme: the terminal's own named colors on its own background.
-- settings.lua picks a theme with `tui.theme = daw.theme.<name>`; copy this
-- file to theme/<name>.lua to make your own. Each color is a name, an index
-- 0 to 255, or "#rrggbb"; each role below takes one, from the palette or not.
local palette = {
	primary = "blue", -- interactable
	accent = "green", -- live signal, playing
	warn = "yellow",
	error = "red",
	neutral_dark = "dark_gray", -- nothing to show
	neutral_light = "gray",
	text = "white", -- text on a filled background
	surface = {
		-- primary, the frame's background, is left unset: the terminal's own
		secondary = "dark_gray", -- a raised box: help and the quit prompt
	},
}

return {
	palette = palette,
	mode = {
		navigate = palette.primary, -- NAVIGATE: the footer's mode tab and the focused node; the scene title and menu in every mode
		instrument = palette.accent, -- INSTRUMENT: the footer's mode tab and the focused node
	},
	shortcut = palette.primary, -- a shortcut key where it shows, in NAVIGATE
	monitor = {
		peak = {
			active = palette.accent, -- the bar
			warn = palette.warn, -- the bar above monitor.peak.warn
			clip = palette.error, -- the bar, clipped, and the clip history
			muted = palette.neutral_light, -- a muted node's bar, whatever its level
			floor = palette.primary, -- the mark of a live tap below the meter floor
		},
		scope = {
			active = palette.accent, -- the trace
			muted = palette.neutral_light, -- the trace of a muted node
			grid = palette.neutral_dark, -- the zero line
			floor = palette.primary, -- the trace of a live tap below the meter floor
		},
		spectrum = {
			active = palette.accent, -- the bars
			muted = palette.neutral_light, -- the bars of a muted node
			floor = palette.primary, -- the mark of a column below the spectrum floor
		},
		tuner = {
			exact = palette.accent, -- the needle and note within monitor.tuner.exact
			near = palette.primary, -- within monitor.tuner.near
			off = palette.warn, -- within monitor.tuner.off
			none = palette.neutral_light, -- past monitor.tuner.off, and the dash of no pitch
			grid = palette.neutral_dark, -- the meter's ticks and center
		},
	},
	graph = {
		inactive = palette.neutral_dark, -- a node with no tap; a row number in INSTRUMENT
		live = palette.text, -- an unmuted edge and its arrow
	},
	fps = {
		ok = palette.warn, -- the footer's frame rate below tui.fps.good.floor; plain above it
		bad = palette.error, -- below tui.fps.ok.floor
	},
	meter = {
		ok = palette.accent, -- latency or a level in health
		warn = palette.warn, -- past its warn
		danger = palette.error, -- past its danger
		inactive = palette.neutral_dark, -- a meter's empty track and dim labels
		max = palette.neutral_light, -- a latency bar's max mark
	},
	log = {
		error = palette.error, -- an error, and its count in the footer
		warn = palette.warn, -- a warning, its count, and events lost
		info = palette.accent, -- an info event
		debug = palette.primary, -- a debug event
		trace = palette.neutral_light, -- a trace event
		inactive = palette.neutral_dark, -- a row's time and keys
	},
	popup = {
		border = palette.warn, -- help and the quit prompt's frame
		background = palette.surface.secondary, -- their fill
		key = palette.primary, -- every key name in them
		text = palette.text, -- what the keys do, headings, and the words
		under = palette.neutral_dark, -- what they cover, grayed out
	},
	keyboard = {
		white = "white", -- a white key of a MIDI box's strip
		black = "black", -- a black key
		background = "gray", -- behind the keys
		pressed = palette.accent, -- a held key inside the strip
		above = "light_magenta", -- a held note above the strip, folded in
		below = "magenta", -- a held note below the strip, folded in
	},
	background = palette.surface.primary, -- the whole frame's fill; unset keeps the terminal's
}
