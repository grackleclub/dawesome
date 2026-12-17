# tuning

Note to Hz: any function from MIDI note to Hz. `tuning/a440_12tet.lua` is `synth.tuning.a440_12tet`, and a scene with no `tuning` uses it.

```lua
synth.scene({ tuning = synth.tuning.a440_12tet })
synth.tuning.equal({ tones = 19 }) -- the builder
```

`equal` is the builder's, so no file here can be named `equal.lua`.
