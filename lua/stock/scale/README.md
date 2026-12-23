# scale

Tones above a root, rising from 0. `scale/dorian.lua` is `daw.scale.dorian`; `nickname` is shown in views.

| file | nickname |
| --- | --- |
| `ionian` | major |
| `dorian` | halo |
| `phrygian` | dark |
| `lydian` | bright |
| `mixolydian` | blues |
| `aeolian` | minor |
| `locrian` | metal |
| `chromatic` | |

```lua
daw.scale({ system = daw.system.tone_12, tones = { 0, 2, 3, 5, 7, 9, 10 } })
daw.scale.ionian:mode(2, { nickname = "halo" })  -- dorian
local d = daw.scale.dorian:on(daw.note.D4)       -- a key: D dorian
d:degree(3)      -- F4, as a one-tone chord
d.chord.V        -- A C♯ E
d.chord.iv:over(d:degree(5))  -- G B♭ D over A
d:transpose(2)   -- E dorian
d:spell(71)      -- "6"
d:name(71)       -- "B", 4
daw.scale.ionian:on(daw.note.D4):name(66)  -- "F♯", 4: D major
daw.scale.ionian:on(daw.note.F4):name(70)  -- "B♭", 4: F major
daw.scale.ionian:on(daw.note.Cs4, { spelled = daw.sharp }):name(61)  -- "C♯", 4
```

A scene's `key` names the notes the TUI shows; without one, D♭ over C♯.
