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
