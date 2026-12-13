# lua

Lua defines not only configuration, but provides functions to the Rust audio engine that define waveforms, slopes, envelopes, the instruments they compose into, and the patterns that may be chained for automated note sequencing.


| file | purpose |
| --- | --- |
| [`synth.lua`](./synth.lua) | the `synth` global every file sees: every module below in one table |
| [`construct.lua`](./construct.lua) | shared `constructor` helper: fields, defaults, stamp (excluded from `synth`) |
| [`slope.lua`](./slope.lua) | envelope curves: shapes from 0 to 1, scaled per stage |
| [`wave.lua`](./wave.lua) | waveform shapes |
| [`osc.lua`](./osc.lua) | the oscillator: one waveform, or several blended by position |
| [`envelope.lua`](./envelope.lua) | envelope generator |
| [`tuning.lua`](./tuning.lua) | tunings: MIDI note to Hz, equal temperament by default |
| [`scene.lua`](./scene.lua) | `synth.scene`: what a file returns; tempo, the sequences it plays, input, tuning, filter |
| [`instrument.lua`](./instrument.lua) | `synth.instrument`, and the notes it plays: `lead:note(60)`, `lead:notes({…})` |
| [`input.lua`](./input.lua) | `synth.input`: inputs: keyboard, midi, audio; note sources are listed in a scene's `input` |
| [`input/source.lua`](./input/source.lua) | `:connect`, shared by every note source (excluded from `synth`) |
| [`input/keyboard.lua`](./input/keyboard.lua) | mapping character keyboards to MIDI; `keys:connect(lead)` |
| [`input/midi.lua`](./input/midi.lua) | `synth.input.midi`: a MIDI device's notes, by `device` and `channel`; `pads:connect(drums)` |
| [`input/audio.lua`](./input/audio.lua) | `synth.input.audio`: hardware device input |
| [`output.lua`](./output.lua) | `synth.output`: outputs: audio |
| [`output/audio.lua`](./output/audio.lua) | `synth.output.audio`: hardware device output |
| [`filter.lua`](./filter.lua) | filters for the summed output |
| [`sequence.lua`](./sequence.lua) | steps, or patterns in a chain, resolved to the notes each step starts |
| [`default.lua`](./default.lua) | what plays when no file is given |
| [`example.lua`](./example.lua) | test validator and example |
| [`loading.lua`](./loading.lua) | records which custom file is loading, so its instrument is labelled by file name |
| [`config/options.lua`](./config/options.lua) | `config.lua` options, ordered; from which `synth config` builds LuaLS defs and file |
| [`config/migrations.lua`](./config/migrations.lua) | renamed options and values, by release; used by `synth config` |
| [`custom/`](./custom) | starters and guides written by `synth custom`; `globals.lua` declares `synth` for lua-language-server |

## terms

| term | type | definition |
| ---  | ---  | ---        |
| cycle | `[]f32` | one wavetable waveform, baked `TABLE_SIZE` points long; `waveforms` gives one cycle each |
| constant | table | a fixed choice: a value on `synth`, never a string: `stream = synth.output.audio` |
| `repeats` | | what a sequence does: its note events play again; a clip loops instead |
