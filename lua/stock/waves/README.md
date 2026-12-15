# waves

Waveforms: phase (0 to 1) to amplitude (-1 to 1). `waves/sine.lua` is `synth.wave.sine`.

```lua
synth.osc({ waveforms = { synth.wave.saw, synth.wave.sine } })
synth.lfo({ wave = synth.wave.triangle })
```
