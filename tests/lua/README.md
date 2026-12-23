# tests/lua

Lua tests fixtures evaluated by Rust tests, linted with `lint:lua` and `lint:stylua` 

| folder | what the test checks |
|---|---|
| `loader/` | `require` beside a scene, and in a `DAWESOME_HOME` (`loader/home/`); one folder per case |
| `bench/` | not a test: the scenes `benches/render.rs` and `benches/instructions.rs` play, one per voice count, built by `chord.lua` |
| `lsp/` | each file gets the lua-language-server diagnostic on its first line, `-- expect: <code>`, in a `DAWESOME_HOME` (`lint:lsp`) |
| `reject/` | fails to load with the error on its first line, `-- expect: 3 ErrorKind::OutOfRange { value: 2.0, .. }`: the line, or `-`, then the kind in Debug form; `..` skips fields |
| `warn/` | loads with exactly the diagnostics its first lines list, one `-- expect: 10 LowPeak { wave: None, .. }` each |
| `midi/` | scenes of the MIDI end to end tests in `src/input/midi/end_to_end.rs`; `{port}` stands for the test's virtual port |
| `live/` | effects for `src/script/live.rs`, which the audio callback would call once per sample: two that work (`svf.lua`, `reverb.lua`), and one per way of failing, each named for what it does |
| `cases/` | the Lua of Rust tests that assert computed values, loaded by name with `case("<name>")` or by path from `tests/*.rs`; each file is named for its test |

A new `reject/` or `warn/` case is a new file; not Rust changes.
