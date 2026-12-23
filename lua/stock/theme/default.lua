-- The palette the TUI's colors are taken from. settings.lua reads it as
-- `local palette = daw.theme.default`; copy this file to theme/<name>.lua
-- and name daw.theme.<name> there to use your own.
-- Each color is a name, an index 0 to 255, or "#rrggbb".
return {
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
