# theme

Palettes: the semantic colors the TUI's color settings are taken from. `theme/default.lua` is `daw.theme.default`.

```lua
-- settings.lua
local palette = daw.theme.default
return {
	tui = { mode = { color = { navigate = palette.primary } } },
}
```

To swap the palette, change that one line to another theme, such as `daw.theme.dark` for `theme/dark.lua`. To alter one, copy `theme/default.lua` to a new file and edit its colors. Each color is a name (`blue`, `dark_gray`, `light_cyan`), an index 0 to 255, or `"#rrggbb"`.
