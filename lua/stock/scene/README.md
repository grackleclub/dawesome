# scene

Scenes to play, by name.

```sh
dawesome tui          # scene/default.lua
dawesome tui lick     # scene/lick.lua
dawesome check lick   # validate scene/lick
dawesome check wave   # every file in wave/
dawesome check        # every file in DAWESOME_HOME

dawesome play lick    # ./lick if it exists, else scene/lick.lua
```

A scene file returns `daw.scene({…})`: tempo, sequences (`play`), `input`, `tuning`, and `filter`.

An input plays nothing until connected:

```lua
local keys = daw.input.keyboard()
keys:connect(lead)
keys:connect(pad) -- both play
return daw.scene({ input = { keys } })
```

A scene with no `input` plays only its sequences.

Chords come from a key. `daw.chord` ones play in their sequence's key, else the scene's:

```lua
local verse = daw.sequence({ steps = { lead:note(daw.chord.I), lead:note(daw.chord.V:over(3)) } })
return daw.scene({
	key = daw.scale.ionian:on(daw.note.C4),
	play = { daw.sequence({ chain = { verse, verse:transpose(2) } }) }, -- then in D
})
```
