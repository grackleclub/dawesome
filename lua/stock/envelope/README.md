# envelope

Attack, decay, sustain, release. `envelope/default.lua` is `synth.envelope.default`: an instrument with no envelope uses it, and an envelope's missing fields come from it.

```lua
synth.instrument({ envelope = synth.envelope.default })
synth.envelope({ attack = 5, release = 300 }) -- the rest from envelope/default.lua
```
