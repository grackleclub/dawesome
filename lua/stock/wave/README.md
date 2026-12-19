# wave

Waveforms: phase (0 to 1) to amplitude (-1 to 1). `wave/sine.lua` is `daw.wave.sine`.

```lua
daw.osc({ waveforms = { daw.wave.saw, daw.wave.sine } })
daw.lfo({ wave = daw.wave.triangle })
```
