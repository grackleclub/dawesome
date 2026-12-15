# instruments

Sound sources: an oscillator, an envelope, and how many notes at once. `instruments/lead.lua` is `synth.instrument.lead`.

Build an instrument once; it plays its notes, here a ii-V-I in C:

```lua
local custom = synth.instrument({...})
custom:note(60)

local ii = { custom:notes({ 62, 65, 69, 72 }) } -- Dm7
local V = { custom:notes({ 55, 59, 62, 65 }) } -- G7
local I = { custom:notes({ 60, 64, 67, 71 }) } -- Cmaj7
synth.sequence({ chain = { ii, V, I } })
```

Reports label an instrument by its `name`, else its file here, else its line.
