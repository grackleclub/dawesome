# script

The only place `mlua` appears. Loads a scene, checks it, and bakes it into [`spec`](../spec) data; Lua is dropped once the scene is returned.

| file | purpose |
| --- | --- |
| [`structure.rs`](./structure.rs) | walks constructor stamps; kinds, cycles, paths |
| [`schema.rs`](./schema.rs) | what values are valid, declared once |
| [`chunks.rs`](./chunks.rs) | short chunk names within Lua's 60-byte limit, mapped back to paths |
| [`error.rs`](./error.rs) | `Error`: why a scene failed (`kind`) and where (`path`, `at`) |
| [`fault.rs`](./fault.rs) | `LuaFault`: errors stock Lua raises with `fail(kind, data)` |
| [`sandbox.rs`](./sandbox.rs) | the allowlisted environment user Lua runs in: `daw` as a global, every other global strict |
| [`bake.rs`](./bake.rs) | instrument to wavetable and envelope |
| [`feed.rs`](./feed.rs) | the scene's `play` to one timeline |
| [`keymap.rs`](./keymap.rs) | keyboard layout to keymap |
| [`effect.rs`](./effect.rs) | one entry of the scene's `effects`: a filter table, or a `daw.dsp` value read as the text of its file and built once so a bad one fails at load |
| [`filter.rs`](./filter.rs) | filter table to `Filter` and its report |
| [`config.rs`](./config.rs) | `settings.lua`, read once at startup; [`rewrite.rs`](./config/rewrite.rs): an outdated one written again from its values |
| [`home.rs`](./home.rs) | stock files and `.meta.lua` |
| [`folders.rs`](./folders.rs) | `daw.wave` and the like: `DAWESOME_HOME`'s files as values |
| [`scenes.rs`](./scenes.rs) | a name or path to its file, for every command |
| [`presets.rs`](./presets.rs) | one preset checked on its own: its kind, then baked |
| [`sync.rs`](./sync.rs) | `edit --sync`: missing stock files, and an outdated `settings.lua` rewritten, the old one kept as `settings.lua.bak` |
| [`log.rs`](./log.rs) | `daw.log` and `print`: log events and diagnostics |
| [`monitors.rs`](./monitors.rs) | `daw.monitor` values, revealed with `tui.monitor.show` |
| [`devices.rs`](./devices.rs) | a device file per newly connected MIDI device |
| [`live.rs`](./live.rs) | a Lua effect the audio callback calls once per sample, in a Lua state of its own: JIT off, no allocation, a time budget; `links` builds a scene's effects for the player |

```mermaid
flowchart TD
    source[scene.lua] --> eval
    eval --> structure
    structure --> tuning --> freqs
    structure --> keymap
    structure --> filter
    structure --> play[feed: each sequence in play]
    play --> bake
    bake & freqs & keymap & filter --> Scene[("spec::Scene")]
    schema -. validates .-> bake & filter & keymap
```

## baking

An instrument reaches [`audio`](../audio) as one cycle of waveform and an amplitude envelope that scales it. The waveform loops at pitch for as long as the note sounds, in every stage.

### waveform

Rust calls the Lua waveform once per point across `wave.table_size` in `settings.lua`, with phase from 0 to 1, and clamps each value to -1..1. Playback steps through the table at a rate set by pitch: twice the step is an octave up. Phase is usually fractional, so playback interpolates between neighbouring entries.

The stock 2048 is large enough that every note above `sample_rate / 2048` advances at least one entry per sample, so no playable pitch stretches the shape, and small enough to stay in L1.

### envelope

The envelope is baked in four parts:
- attack: 0 to 1
- decay: 1 to `sustain_level`
- sustain: a level, not a curve[^sustain]
- release: `sustain_level` to 0

[^sustain]: The waveform keeps looping while the note is held, or for a fixed duration, or until interrupted; the envelope just stops moving.

Rust calls each stage's curve once per point across `slope.points + 1`, with t from 0 to 1, and clamps each value to 0..1. The points are the same whatever the stage's length: render stretches the curve over the stage's `ms` at the device's rate and scales it from the stage's start level to its end. Neither length nor sample rate is baked in.
