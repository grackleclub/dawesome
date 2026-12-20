# temperament

The frequency ratio of each tone, root (1) to period. `temperament/just_12.lua` is `daw.temperament.just_12`; a tuning pins one to a frequency.

```lua
-- every tone of the octave, not only a scale's: 12 tones, then the period
daw.temperament({
	ratios = { 1, 16 / 15, 9 / 8, 6 / 5, 5 / 4, 4 / 3, 45 / 32, 3 / 2, 8 / 5, 5 / 3, 9 / 5, 15 / 8, 2 },
})
daw.temperament.equal(19) -- 19 equal tones per octave
daw.temperament.equal(13, 3) -- Bohlen-Pierce: 13 tones per 3:1
```

`equal` is the builder's, so no file here can be named `equal.lua`.
