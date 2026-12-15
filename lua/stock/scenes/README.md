# scenes

Scenes to play, by name.

```sh
synth tui          # scenes/default.lua
synth tui lick     # scenes/lick.lua
synth check lick   # validate

synth play lick    # ./lick if it exists, else scenes/lick.lua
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
