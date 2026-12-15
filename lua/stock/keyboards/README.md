# keyboards

Key layouts: which key plays which note, and the octave and help keys. `keyboards/qwerty.lua` is `synth.keyboard.qwerty`.

```lua
synth.input.keyboard({ layout = synth.keyboard.dvorak })
```

Each is built by `synth.input.keyboard.grid` from a template of the physical rows, so one position plays the same note in every layout.
