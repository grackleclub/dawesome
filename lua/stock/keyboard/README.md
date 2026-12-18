# keyboard

Key layouts: which key plays which note, and every control key (stop, scope, scroll, quit, octave, help). `keyboard/qwerty.lua` is `synth.keyboard.qwerty`; a keyboard with no layout uses it.

```lua
synth.input.keyboard({ layout = synth.keyboard.dvorak })
synth.input.keyboard({ stop = { "`" } }) -- one key rebound, the rest from the layout
```

Each is built by `synth.input.keyboard.grid` from a template of the physical rows, so one position plays the same note in every layout. A layout missing a control key fails to load; an empty list leaves that control unbound, except `stop`, and `quit` with `quit_now`.

For your own bindings, copy a layout to a new file and edit it: `keyboard/qwerty_alt.lua` is `synth.keyboard.qwerty_alt`.
