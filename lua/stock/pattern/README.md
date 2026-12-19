# pattern

Reusable steps: a function from an instrument to a list of steps. `pattern/lick.lua` is `daw.pattern.lick`.

```lua
local lick = daw.pattern.lick(lead)
daw.sequence({ division = 4, chain = { lick } })
```
