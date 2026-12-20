# system

How many tones a period has and how musicians name them; no pitches. `system/tone_12.lua` is `daw.system.tone_12`, and `daw.note` is its note names.

```lua
daw.note.D4                          -- 62
daw.system.tone_12.spell(4, 6)       -- "♯4"
```

`daw.system` checks only `tones`, `note`, and `spell`; naming letters also needs `letters` and `accidentals`.
