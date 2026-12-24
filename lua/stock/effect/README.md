# effect

What a scene's `effects` run on the summed output, in the order listed. `effect/lowpass.lua` is `daw.effect.lowpass`.

```lua
daw.scene({ effects = { daw.effect.lowpass, daw.effect.reverb } })
```

| file | effect |
| --- | --- |
| `lowpass.lua` | a filter the engine runs, set by a few numbers |
| `reverb.lua` | a reverb written in Lua with `daw.dsp`, which the audio thread calls once per sample |

A `daw.dsp` file is the one thing its file returns, and it costs far more than an engine filter. It is stopped, and the output carries on without it, when it raises, builds a table or a string per sample, returns anything but a finite number, or is still running when the callback's budget runs out.
