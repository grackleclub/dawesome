# keyboard

Key layouts: which key plays which note, and every control key (stop, scope, scroll, quit, octave, help, and the `normal` keys of `NORMAL` mode). `keyboard/qwerty.lua` is `daw.keyboard.qwerty`; a keyboard with no layout uses it.

```lua
daw.input.keyboard({ layout = daw.keyboard.dvorak })
daw.input.keyboard({ stop = { "`" } }) -- one key rebound, the rest from the layout
```

Each is built by `daw.input.keyboard.grid` from a template of the physical rows, so one position plays the same note in every layout. A layout missing a control key fails to load; an empty list leaves that control unbound, except `stop`, and `quit` with `quit_now`.

For your own bindings, copy a layout to a new file and edit it: `keyboard/qwerty_alt.lua` is `daw.keyboard.qwerty_alt`.

Every layout takes the `normal` defaults (`hjkl` and the arrows move focus, `i` instrument, `o` scope, `s` spectrum, `g` gain, `t` tuner, `d` debug, `1` to `9` rows); a layout or keyboard sets `normal = { scope = { "x" } }` to change only the ones it names.
