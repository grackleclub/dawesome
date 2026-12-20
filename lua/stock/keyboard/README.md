# keyboard

Key layouts: which key plays which note, and every control key (stop, scope, scroll, quit, octave, help). `keyboard/qwerty.lua` is `daw.keyboard.qwerty`; a keyboard with no layout uses it.

```lua
daw.input.keyboard({ layout = daw.keyboard.dvorak })
daw.input.keyboard({ stop = { "`" } }) -- one key rebound, the rest from the layout
daw.input.keyboard({ key = daw.scale.dorian:on(daw.note.D4) }) -- `a` plays D4, and every key D dorian
```

Each is built by `daw.input.keyboard.grid` from a template of the physical rows, so one position plays the same note in every layout. Along a row each key is the next degree of the keyboard's key; without a key, the next semitone from A4 on the anchor. Rows are `offset` apart: degrees (`offset = 3`) or tones (`offset = daw.tones(5)`, a 4th, the stock layouts' own). Without one, a row is an octave up when the scale fits in a row, else it starts where the row below ends. A layout missing a control key fails to load; an empty list leaves that control unbound, except `stop`, and `quit` with `quit_now`.

For your own bindings, copy a layout to a new file and edit it: `keyboard/qwerty_alt.lua` is `daw.keyboard.qwerty_alt`.
