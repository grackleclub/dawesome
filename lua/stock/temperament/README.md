# temperament

The frequency ratio of each step, root (1) to period. `temperament/just_12.lua` is `daw.temperament.just_12`; a tuning pins one to a frequency.

```lua
daw.temperament({ ratios = { 1, 9 / 8, 5 / 4, 4 / 3, 3 / 2, 5 / 3, 15 / 8, 2 } })
daw.temperament.equal(19) -- 19 equal steps per octave
daw.temperament.equal(13, 3) -- Bohlen-Pierce: 13 steps per 3:1
```

`equal` is the builder's, so no file here can be named `equal.lua`.
