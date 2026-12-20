# keyboard

Key layouts: which key plays which note, and every control key (stop, scope, scroll, quit, octave, help). `keyboard/qwerty.lua` is `daw.keyboard.qwerty`; a keyboard with no layout uses it.

```lua
daw.input.keyboard({ layout = daw.keyboard.dvorak })
daw.input.keyboard({ stop = { "`" } }) -- one key rebound, the rest from the layout
daw.input.keyboard({ key = daw.scale.dorian:on(daw.note.D4) }) -- `a` plays D4, and every key D dorian
```

Each is built by `daw.input.keyboard.grid` from a template of the physical rows, so one position plays the same note in every layout. Along a row each key is the next degree of the keyboard's key; without a key, the next semitone from A4 on the anchor. Rows are `offset` tones apart: 5 for fourths, as a bass, or 7 for fifths, as a mandolin; in a key, each row starts on the scale note that many tones above the row below's start, or the one just below it: in C major with 5, rows start on G, C, F, A. A layout missing a control key fails to load; an empty list leaves that control unbound, except `stop`, and `quit` with `quit_now`.

For your own bindings, copy a layout to a new file and edit it: `keyboard/qwerty_alt.lua` is `daw.keyboard.qwerty_alt`.
