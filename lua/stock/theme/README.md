# theme

Palettes: the semantic colors the TUI's color settings are taken from. `theme/default.lua` is `daw.theme.default`.

- `default`: the terminal's own named colors on its own background.
- `dracula`: Dracula's published palette, in hex.
- `tokyonight`: Tokyo Night's night palette, in hex.

The hex themes paint their own `background` over the whole frame, and are meant for a dark terminal. A theme without one keeps the terminal's background.

```lua
-- settings.lua
local palette = daw.theme.default
return {
	tui = { mode = { color = { navigate = palette.primary } } },
}
```

To swap the palette, change that one line to another theme, such as `daw.theme.dracula`. To alter one, copy a theme to a new file, such as `theme/mine.lua` for `daw.theme.mine`, and edit its colors. Each color is a name (`blue`, `dark_gray`, `light_cyan`), an index 0 to 255, or `"#rrggbb"`.
