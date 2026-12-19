# scene

Scenes to play, by name.

```sh
synth tui          # scene/default.lua
synth tui lick     # scene/lick.lua
synth check lick   # validate scene/lick
synth check wave   # every file in wave/
synth check        # every file in SYNTH_HOME

synth play lick    # ./lick if it exists, else scene/lick.lua
```

A scene file returns `synth.scene({…})`: tempo, sequences (`play`), `input`, `tuning`, and `filter`.

An input plays nothing until connected:

```lua
local keys = synth.input.keyboard()
keys:connect(lead)
keys:connect(pad) -- both play
return synth.scene({ input = { keys } })
```

A scene with no `input` plays only its sequences.
