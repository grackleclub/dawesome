# theme

Themes: each file holds a `palette` and every color the TUI draws, its roles, assigned from that palette. `theme/default.lua` is `daw.theme.default`.

- `default`: the terminal's own named colors on its own background.
- `dracula`: Dracula's published palette, in hex.
- `tokyonight`: Tokyo Night's night palette, in hex.

Each palette's `surface` holds its backgrounds: `surface.primary` for the whole frame, and `surface.secondary` for a raised box, help and the quit prompt. The hex themes set both and are meant for a dark terminal; `default` leaves `surface.primary` unset, keeping the terminal's background.

To swap themes, pick one in settings.lua:

```lua
-- settings.lua
return {
	tui = { theme = daw.theme.dracula },
}
```

To make your own, copy a theme to a new file, such as `theme/mine.lua` for `daw.theme.mine`, and edit its palette or its roles. A role your theme leaves out takes the default theme's. Each color is a name (`blue`, `dark_gray`, `light_cyan`), an index 0 to 255, or `"#rrggbb"`.

To change one role and keep the rest of the theme, set it under `tui.color`, nested as a theme nests it:

```lua
-- settings.lua
return {
	tui = { color = { monitor = { spectrum = { muted = "magenta" } } } },
}
```

`dawesome edit --restore theme/default` brings back a stock theme you changed.
