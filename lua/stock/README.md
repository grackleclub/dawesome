# synth

Bootstrap for `SYNTH_HOME`. synth creates it with a folder per kind and writes the stock files into it:

```
scenes/default.lua
scenes/lick.lua
instruments/lead.lua
instruments/sweep.lua
waves/saw.lua
waves/sine.lua
waves/square.lua
waves/triangle.lua
keyboards/azerty.lua
keyboards/colemak.lua
keyboards/dvorak.lua
keyboards/qwerty.lua
keyboards/qwertz.lua
tunings/a440_12tet.lua
patterns/lick.lua
effects/lowpass.lua
```

Play a scene in `scenes/` by name:

```sh
synth play lick    # ./lick if it exists, else scenes/lick.lua
synth tui lick
synth check lick
synth tui          # scenes/default.lua
```

| folder | holds |
| --- | --- |
| `devices/` | MIDI devices, written when synth first sees one |
| [`scenes/`](./scenes) | scenes, played by name |
| [`instruments/`](./instruments) | waveform and envelope |
| [`waves/`](./waves) | phase to amplitude |
| [`effects/`](./effects) | filters for the summed output |
| [`keyboards/`](./keyboards) | layout and control keys |
| [`tunings/`](./tunings) | MIDI note to Hz |
| [`patterns/`](./patterns) | steps for a sequence |

`SYNTH_HOME` defaults to `$XDG_DATA_HOME/synth` (or `%APPDATA%\synth`) when unset. `synth edit --path` prints it.

## edit

```sh
synth edit            # this folder
synth edit settings   # settings.lua
synth edit lick       # scenes/lick.lua
synth edit --path     # print the path instead of opening it
synth edit --restore waves/triangle   # the stock version, back
```

`settings.lua` holds this machine's settings. Uncomment a line to change it. No scene can be named `settings`.

Editor, first found: `$VISUAL`, `$EDITOR`, `editor` in `settings.lua`, `code --wait` in VS Code, `notepad` on Windows, `vi`.

## synth

Every file synth runs, scenes, `settings.lua`, and the files here, sees `synth` as a global, as Neovim's Lua sees `vim`; no file requires it. Every other global is strict: reading a name nothing defined is an error at its line, and assigning one is an error that says to use `local`.

A scene file returns `synth.scene({…})`: tempo, sequences (`play`), `input`, `tuning`, and `filter`.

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

An input plays nothing until connected:

```lua
local keys = synth.input.keyboard()
keys:connect(lead)
keys:connect(pad) -- both play
return synth.scene({ input = { keys } })
```

A scene with no `input` plays only its sequences.

## synth.wave, synth.instrument, …

Each file here is a value: `instruments/bass.lua` is `synth.instrument.bass`, run on first read. A folder with an `init.lua` counts as a file. An unknown name errors with the names there are: `no instrument 'bas' in instruments/; have bass`. Scenes are played, never values. A builder's own fields come first: `synth.tuning.equal` is the builder, and a `tunings/equal.lua` fails to load, named.

`.meta.lua` holds editor definitions for these files: `synth.device.` completes, and a misspelled name is flagged. synth rewrites it when a file is added or removed.

```lua
local bass = synth.instrument.bass
local keystep = synth.input.midi({ device = synth.device["arturia-keystep-32"] })
keystep:connect(bass)
```

## synth.log

```lua
synth.log.info("cutoff", { hz = 800 })            -- a message, then optional fields
synth.log.warn("no tuning for this key", { key = 61 })
```

| level | for | `synth check` |
| --- | --- | --- |
| `error` | fatal error blocks continuation | shown, fails |
| `warn` | it works, but probably not as meant | shown, fails |
| `info` | the narrative; `print` is `info` | shown |
| `debug` | the inner workings | shown with `-v` |

Every level goes to the log: `synth log`.

## devices

A scene with MIDI input adds `devices/<slug>.lua` for each connected MIDI device without one, and never touches an existing file. `Arturia KeyStep 32` is `arturia-keystep-32`.

With no MIDI system, nothing is added.

## require

`require` finds files beside the scene, then the files here: `a.b` is `a/b.lua` or `a/b/init.lua`. Nothing resolves from the shell's working directory or the system's Lua folders. Your own code can live in any file or folder: `require("helpers.chords")` is `helpers/chords.lua`.

`synth` and `synth.*` are built in; no file replaces them.

```mermaid
flowchart TD
    require["require(name)"] --> builtin{synth or synth.*?}
    builtin -- yes --> embedded[the built-in]
    builtin -- no --> song[the scene's folder]
    song -- not found --> home[SYNTH_HOME]
    home -- not found --> error[error naming every file tried]
```

## stock files

synth writes the stock files when it creates this folder, and never writes into it unasked. A file you change is yours; a file you delete stays deleted, and whatever uses it fails naming it.

`synth doctor` lists stock files missing here, deleted or new in a later synth, each with its restore line. `synth edit --restore` fetches every missing one.

## guides

The stock files include this `README.md`, an `AGENTS.md` for coding agents, and a `.gitignore` that hides `.meta.lua`.

`.luarc.json` sets up lua-language-server for LuaJIT and loads synth's definitions from `.meta.lua`. `synth edit` writes it when missing. An existing one without `.meta.lua` changes only on a yes; otherwise the line to add is printed.
