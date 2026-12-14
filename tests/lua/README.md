# tests/lua

Lua tests fixtures evaluated by Rust tests, linted with `lint:lua` and `lint:stylua` 

| folder | what the test checks |
|---|---|
| `loader/` | `require` beside a scene, and `synth.custom` in a custom folder (`loader/custom/`); one folder per case |
| `bench/` | not a test: the scenes `benches/render.rs` and `benches/instructions.rs` play, one per voice count, built by `chord.lua` |
| `lsp/` | each file gets the lua-language-server diagnostic on its first line, `-- expect: <code>`, in a custom folder (`lint:lsp`) |
| `reject/` | each file fails to load with the error on its first line, `-- expect: …`; `{file}` stands for the file's name. An optional second line, `-- expect-variant: ErrorKind::Variant { field: value, .. }`, matches the error's `kind()`: each listed field must equal that field's Debug text, and without `..` the listed fields must be all of them |
| `warn/` | each file loads with exactly the diagnostics its first lines list, one `-- expect: <kind> <line> <message>` each; `<line>` is `-` for none and `\t` is a tab |
| `midi/` | scenes of the MIDI end to end tests in `src/input/midi/end_to_end.rs`; `{port}` stands for the test's virtual port |
| `cases/` | the Lua of Rust tests that assert computed values, loaded by name with `case("<name>")` or by path from `tests/*.rs`; each file is named for its test |

A new `reject/` or `warn/` case is a new file; not Rust changes.
