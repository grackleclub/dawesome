# keyboard

Key layouts: which key plays which note, and every control key (stop, scroll, quit, octave, help, and the `navigate` keys of `NAVIGATE` mode). `keyboard/qwerty.lua` is `daw.keyboard.qwerty`; a keyboard with no layout uses it.

```lua
daw.input.keyboard({ layout = daw.keyboard.dvorak })
daw.input.keyboard({ stop = { "`" } }) -- one key rebound, the rest from the layout
daw.input.keyboard({ key = daw.scale.dorian:on(daw.note.D4) }) -- `a` plays D4, and every key D dorian
```

Each layout is built by `daw.input.keyboard.grid` from a template of the physical rows.

- Along a row, each key is one tone up from A4 on the anchor. With a key, the anchor plays the tonic and each key is one scale degree up.
- Rows are `offset` tones apart: 5 for fourths, 7 for fifths. With a key, a row starts on the scale note `offset` tones up, or the one below it. In C major with 5, rows start on G, C, F, A.

A layout missing a control key fails to load. An empty list leaves that control unbound, except `stop`, and `quit` with `quit_now`.

For your own bindings, copy a layout to a new file and edit it: `keyboard/qwerty_alt.lua` is `daw.keyboard.qwerty_alt`.

Every layout takes the `navigate` defaults (`hjkl` and the arrows move focus, `i` instrument, `o` oscilloscope, `s` spectrograph, `g` gain, `t` tuner, `d` diagnostics, `tab` and `backtab` the next and previous node with a tap, `1` to `9` rows); a layout or keyboard sets `navigate = { oscilloscope = { "x" } }` to change only the ones it names.
