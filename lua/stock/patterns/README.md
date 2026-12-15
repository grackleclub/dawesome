# patterns

Reusable steps: a function from an instrument to a list of steps. `patterns/lick.lua` is `synth.pattern.lick`.

```lua
local lick = synth.pattern.lick(lead)
synth.sequence({ division = 4, chain = { lick } })
```
