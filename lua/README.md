# lua

Lua defines not only configuration, but provides functions to the Rust audio engine that define waveforms, slopes, envelopes, the instruments they compose into, and the patterns that may be chained for automated note sequencing.


| file | purpose |
| --- | --- |
| [`synth.lua`](./synth.lua) | the `synth` global every file sees: every module below in one table |
| [`construct.lua`](./construct.lua) | `constructor` helper: fields, defaults, stamp; internal, not on `synth` |
| [`slope.lua`](./slope.lua) | envelope curves: shapes from 0 to 1, scaled per stage |
| [`wave.lua`](./wave.lua) | waveform shapes |
| [`osc.lua`](./osc.lua) | the oscillator: one waveform, or several blended by position |
| [`envelope.lua`](./envelope.lua) | envelope generator |
| [`tuning.lua`](./tuning.lua) | tunings: MIDI note to Hz, equal temperament by default |
| [`scene.lua`](./scene.lua) | `synth.scene`: a scene file's return value: tempo, sequences, input, tuning, filter |
| [`instrument.lua`](./instrument.lua) | `synth.instrument` and its notes: `lead:note(60)`, `lead:notes({…})` |
| [`input.lua`](./input.lua) | `synth.input`: keyboard, midi, and audio |
| [`input/connect.lua`](./input/connect.lua) | `:connect` for every input; internal, not on `synth` |
| [`input/keyboard.lua`](./input/keyboard.lua) | mapping character keyboards to MIDI; `keys:connect(lead)` |
| [`input/midi.lua`](./input/midi.lua) | `synth.input.midi`: a MIDI device's notes, by `device` and `channel`; `pads:connect(drums)` |
| [`input/audio.lua`](./input/audio.lua) | `synth.input.audio`: hardware device input |
| [`output.lua`](./output.lua) | `synth.output`: outputs: audio |
| [`output/audio.lua`](./output/audio.lua) | `synth.output.audio`: hardware device output |
| [`filter.lua`](./filter.lua) | filters for the summed output |
| [`sequence.lua`](./sequence.lua) | `synth.sequence`: steps, or a chain of patterns, resolved to note starts |
| [`default.lua`](./default.lua) | the scene played when no file is given |
| [`example.lua`](./example.lua) | test validator and example |
| [`loading.lua`](./loading.lua) | the custom file now loading, so its instrument is labelled by file name |
| [`config/options.lua`](./config/options.lua) | `config.lua` options, ordered; `synth config` builds its LuaLS defs and file from them |
| [`config/migrations.lua`](./config/migrations.lua) | renamed options and values, by release; used by `synth config` |
| [`custom/`](./custom) | starters and guides written by `synth custom`; `globals.lua` declares `synth` for lua-language-server |

## terms

| term | type | definition |
| ---  | ---  | ---        |
| cycle | `[]f32` | one wavetable waveform, baked `TABLE_SIZE` points long; `waveforms` gives one cycle each |
| constant | table | a fixed choice: a value on `synth`, never a string: `stream = synth.output.audio` |
| `repeats` | | what a sequence does: its note events play again; a clip loops instead |
