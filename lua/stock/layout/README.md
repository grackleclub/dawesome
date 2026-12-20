# layout

MIDI layouts: which note each key plays. `layout/white_keys.lua` is `daw.layout.white_keys`; a MIDI input with no layout uses `piano`.

```lua
daw.input.midi()                                                       -- piano: as pressed
daw.input.midi({ layout = daw.layout.white_keys, key = daw.scale.dorian:on(daw.note.D4) })
```

A layout with `degrees` plays them in the input's key; without a key, chromatically from its `note`. One with `notes` or neither ignores the key.
