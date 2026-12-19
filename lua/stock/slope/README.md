# slope

Curves: time through a stage (0 to 1) to level (0 to 1). `slope/linear.lua` is `daw.slope.linear`; `daw.slope.exponential(n)` builds one.

```lua
daw.envelope({ attack_curve = daw.slope.exponential(2), release_curve = daw.slope.linear })
daw.osc({ waveforms = { daw.wave.saw, daw.wave.sine }, slopes = { daw.slope.linear } })
```
