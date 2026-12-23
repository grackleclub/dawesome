-- Dracula's published palette, for a dark terminal. It paints its own
-- background, so the TUI looks the same whatever the terminal's is.
return {
	primary = "#bd93f9", -- purple
	accent = "#50fa7b", -- green
	warn = "#f1fa8c", -- yellow
	error = "#ff5555", -- red
	neutral_dark = "#44475a",
	neutral_light = "#6272a4",
	text = "#f8f8f2",
	surface = {
		primary = "#282a36", -- the frame
		secondary = "#44475a", -- a raised box: help and the quit prompt
	},
}
