# tuning

A temperament pinned to a frequency. `tuning/equal_a440.lua` is `daw.tuning.equal_a440`, and a scene with no `tuning` uses it.

```lua
daw.scene({ tuning = daw.tuning.just_a440 })
daw.tuning({
	temperament = daw.temperament.equal_12,
	reference = { note = 69, hz = 432 }, -- this note sounds at exactly this
	root = 60, -- where ratio 1 sits; default 60 (C4)
})
```
