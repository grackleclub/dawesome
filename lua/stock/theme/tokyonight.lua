-- Tokyo Night's published palette, the night variant, for a dark terminal.
-- It paints its own background, so the TUI looks the same whatever the
-- terminal's is.
return {
	primary = "#7aa2f7", -- blue
	accent = "#9ece6a", -- green
	warn = "#e0af68", -- yellow
	error = "#f7768e", -- red
	neutral_dark = "#292e42",
	neutral_light = "#565f89",
	text = "#c0caf5",
	surface = {
		primary = "#1a1b26", -- the frame
		secondary = "#292e42", -- a raised box: help and the quit prompt
	},
}
