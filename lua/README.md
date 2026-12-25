# lua

Lua defines not only configuration, but provides functions to the Rust audio engine that define waveforms, slopes, envelopes, the instruments they compose into, and the patterns that may be chained for automated note sequencing.


| file | purpose |
| --- | --- |
| [`daw.lua`](./daw.lua) | the `daw` global every file sees: every module below in one table |
| [`construct.lua`](./construct.lua) | `constructor` helper: fields, defaults, stamp; internal, not on `daw` |
| [`slope.lua`](./slope.lua) | envelope curves: shapes from 0 to 1, scaled per stage |
| [`osc.lua`](./osc.lua) | the oscillator: one waveform, or several blended by position |
| [`envelope.lua`](./envelope.lua) | envelope generator; missing fields from `envelope/gate.lua` |
| [`temperament.lua`](./temperament.lua) | musical temperaments |
| [`tuning.lua`](./tuning.lua) | tunings: a temperament with reference Hz |
| [`system.lua`](./system.lua) | tone systems: tones and their names |
| [`scale.lua`](./scale.lua) | scales: tones above a root |
| [`key.lua`](./key.lua) | keys: a scale on a tonic |
| [`chord.lua`](./chord.lua) | chords: numerals and inversions |
| [`names.lua`](./names.lua) | note names for the TUI |
| [`scene.lua`](./scene.lua) | `daw.scene`: a complete scene: tempo, sequences, input, tuning, key, filter, and monitors |
| [`monitor.lua`](./monitor.lua) | `daw.monitor`: a node's peak, peak history, oscilloscope, spectrum, tuner |
| [`instrument.lua`](./instrument.lua) | `daw.instrument` and notes: `lead:note(60)`, `lead:notes({…})` |
| [`input.lua`](./input.lua) | `daw.input`: keyboard, midi, and audio |
| [`input/connect.lua`](./input/connect.lua) | the `:connect` method: as `keys:connect(lead)` and `midi:connect(lead)` |
| [`input/layout.lua`](./input/layout.lua) | layout presses to notes |
| [`input/keyboard.lua`](./input/keyboard.lua) | mapping character keyboards to MIDI; `keys:connect(lead)` |
| [`input/midi.lua`](./input/midi.lua) | `daw.input.midi`: a MIDI device's notes, by `device` and `channel`; `pads:connect(drums)` |
| [`input/audio.lua`](./input/audio.lua) | `daw.input.audio`: hardware device input |
| [`output.lua`](./output.lua) | `daw.output`: outputs: audio |
| [`output/audio.lua`](./output/audio.lua) | `daw.output.audio`: hardware device output |
| [`filter.lua`](./filter.lua) | filters for the summed output |
| [`sequence.lua`](./sequence.lua) | `daw.sequence`: steps, or a chain of patterns, resolved to note starts |
| [`loading.lua`](./loading.lua) | the file now loading, so its instrument is labelled by file name |
| [`check.lua`](./check.lua) | the scene `dawesome check` bakes one preset in |
| [`config/options.lua`](./config/options.lua) | every `settings.lua` option at its default, shaped as `settings.lua` is, with `key_type` and `key_comment` beside each `key`; `dawesome edit settings` builds its LuaLS defs and file from them |
| [`config/literal.lua`](./config/literal.lua) | a setting's value as Lua source, for `dawesome edit settings` |
| [`stock/`](./stock) | starters and guides written to `DAWESOME_HOME` when dawesome creates it |

## monitors

The TUI's graph shows each tapped node through monitors: `daw.monitor.peak`, `daw.monitor.peak_history`, `daw.monitor.oscilloscope`, `daw.monitor.spectrum` and `daw.monitor.tuner`. `tui.show` in `settings.lua` lists the ones each kind of node starts with:

```lua
tui = { show = {
	voice = { daw.monitor.peak, daw.monitor.oscilloscope },
	input = { daw.monitor.peak, daw.monitor.oscilloscope, daw.monitor.tuner },
	out = { daw.monitor.peak, daw.monitor.oscilloscope, daw.monitor.spectrum },
} }
```

What each monitor reads lives under `monitor`, apart from any one view, so another view reads the same settings. The tuner names the nearest note of the scene's tuning and reads within `monitor.tuner.exact`, `near`, or `off` cents of it:

```lua
monitor = { tuner = { exact = 1, near = 5, off = 15 } }
```

A scene names its own for an instrument, keyed by the instrument itself:

```lua
local lead = daw.instrument.morph
return daw.scene({
	input = { keys },
	show = { [lead] = { daw.monitor.peak, daw.monitor.tuner } },
})
```

At launch a node takes its scene's `show`, else the setting for its kind. On a scene switch, a node the next scene shares, by its role and label, keeps the monitors it was toggled to; one left as it started takes the next scene's own. A key that is not an instrument the scene plays, or a value that is not a list of monitors, fails the load.

## terms

| term | type | definition |
| ---  | ---  | ---        |
| cycle | `[]f32` | one wavetable waveform, baked `wave.table_size` points long; `waveforms` gives one cycle each |
| constant | table | a fixed choice: a value on `daw`, never a string: `stream = daw.output.audio` |
| `repeats` | | a sequence's note events play again; a clip loops instead |
