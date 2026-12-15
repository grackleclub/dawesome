# slopes

Curves: time through a stage (0 to 1) to level (0 to 1). `slopes/linear.lua` is `synth.slope.linear`; `synth.slope.exponential(n)` builds one.

```lua
synth.envelope({ attack_curve = synth.slope.exponential(2), release_curve = synth.slope.linear })
synth.osc({ waveforms = { synth.wave.saw, synth.wave.sine }, slopes = { synth.slope.linear } })
```
