# envelope

Attack, decay, sustain, release. `envelope/gate.lua` is `synth.envelope.gate`: an instrument with no envelope uses it, and an envelope's missing fields come from it.

```lua
synth.instrument({ envelope = synth.envelope.gate })
synth.envelope({ attack = 5, release = 300 }) -- the rest from envelope/gate.lua
```
