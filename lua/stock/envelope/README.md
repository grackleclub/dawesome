# envelope

Attack, decay, sustain, release. `envelope/gate.lua` is `daw.envelope.gate`: an instrument with no envelope uses it, and an envelope's missing fields come from it.

```lua
daw.instrument({ envelope = daw.envelope.gate })
daw.envelope({ attack = 5, release = 300 }) -- the rest from envelope/gate.lua
```
