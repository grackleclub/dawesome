# custom

Bootstrap for the custom folder. `synth edit` creates a folder per kind and writes a starter into each empty one. A folder holding any Lua is left alone.

```
instruments/lead.lua
patterns/lick.lua
effects/lowpass.lua
keyboards/qwerty.lua
tunings/a440_12tet.lua
lick.lua                 # the starter scene, if the root has none
settings.lua             # settings for this machine, every option at its default
```

Play a scene at the root by name:

```sh
synth play lick    # ./lick if it exists, else lick.lua here
synth tui lick
synth check lick
```

| folder | holds |
| --- | --- |
| `devices/` | MIDI devices, written by `synth edit` |
| [`instruments/`](./instruments) | waveform and envelope |
| [`effects/`](./effects) | filters for the summed output |
| [`keyboards/`](./keyboards) | layout and control keys |
| [`tunings/`](./tunings) | MIDI note to Hz |
| [`patterns/`](./patterns) | steps for a sequence |

This folder is `$XDG_DATA_HOME/synth/custom` (`%APPDATA%\synth\custom` on Windows) unless `SYNTH_HOME` names another.

## edit

```sh
synth edit            # opens this folder
synth edit settings   # opens settings.lua, offering to add newer options to an old one
synth edit lick       # opens a scene, found as play finds it
synth edit --path     # prints the folder, or with a name the file; writes nothing
```

`settings.lua` holds the settings for this machine, read at start; uncomment a line to change it. `settings` is a reserved name, never a scene.

`synth edit` opens with `$VISUAL`, else `$EDITOR`, else `editor` in `settings.lua`, else `code --wait` in VS Code's terminal, else `notepad` on Windows, else `vi`, and says which.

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

Reports label an instrument by its `name`, else its custom file, else its line.

An input plays nothing until connected:

```lua
local keys = synth.input.keyboard()
keys:connect(lead)
keys:connect(pad) -- both play
return synth.scene({ input = { keys } })
```

A scene with no `input` plays only its sequences.

## synth.custom

Each file here is a value: `instruments/bass.lua` is `synth.custom.instruments.bass`, run on first read. A folder with an `init.lua` counts as a file. An unknown name errors with the names there are: `no instrument 'bas'; have bass`.

`synth edit` writes editor definitions for these files: `synth.custom.devices.` completes, and a misspelled name is flagged. A file added since shows as unknown until you run `synth edit` again.

```lua
local bass = synth.custom.instruments.bass
local keystep = synth.input.midi({ device = synth.custom.devices["arturia-keystep-32"] })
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

`synth edit` adds `devices/<slug>.lua` for each connected MIDI device without one, and never touches an existing file. `Arturia KeyStep 32` is `arturia-keystep-32`.

```sh
synth edit          # adds devices/arturia-keystep-32.lua, then opens the folder
synth edit --sync   # adds it, opens nothing; synth update runs this
```

With no MIDI system, nothing is added.

## require

`require` finds only files beside the scene, never the files here: `a.b` is `a/b.lua` or `a/b/init.lua` in the scene's folder. Nothing resolves from the shell's working directory or the system's Lua folders.

Every name, `synth` and `synth.*` included, is looked for in the scene's folder first, so a `synth/wave.lua` beside a scene replaces the built-in for that scene.

```mermaid
flowchart TD
    require["require(name)"] --> song[the scene's folder]
    song -- not found --> builtin{a built-in name?}
    builtin -- yes --> edited{edited copy in synth/?}
    edited -- yes --> copy[the copy]
    edited -- no --> embedded[the built-in]
    builtin -- no --> error[error naming every file tried]
```

## built-in copies

`synth edit` also writes a copy of each built-in module into `synth/`: `synth.wave` is `synth/wave.lua`, and `synth` is `synth/init.lua`. Edit a copy and it loads in place of the built-in.

`synth/.base.sha256` records the built-in each copy was written from, in `sha256sum`'s format, so `sha256sum -c .base.sha256` in `synth/` lists edited copies. A copy still matching its base is not used, so a newer built-in reaches you. `synth doctor` shows where each one stands.

```mermaid
stateDiagram-v2
    [*] --> unedited: synth edit
    unedited --> unedited: update refreshes the copy
    unedited --> edited: you edit the copy
    edited --> behind: update changes the built-in
    behind --> unedited: y, overwrite
    behind --> edited: n, keep yours
    behind --> behind: d, show the diff
```

- `synth update` runs `synth edit --sync` once copies exist: it refreshes unedited copies and asks about each copy behind its built-in.
- The question is asked only at a terminal. Elsewhere the copies that are behind are named and kept.
- Keeping yours records the new built-in as its base, so it is not asked about again until the built-in changes again.
- A copy with no record in `.base.sha256` counts as edited and is kept.

## guides

`synth edit` also writes this `README.md`, an `AGENTS.md` for coding agents, and a `globals.lua` that declares `synth` to lua-language-server, to the folder's root. They follow the same rules as the built-in copies, with their own `.base.sha256` beside them.

`.luarc.json` sets up lua-language-server for LuaJIT and loads synth's definitions from `$XDG_DATA_HOME/synth/meta` (`%APPDATA%\synth\meta` on Windows). `synth edit` writes it when missing. An existing one without that folder changes only on a yes; otherwise the line to add is printed. The definitions cover `settings.lua` too.
