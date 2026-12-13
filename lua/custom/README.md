# custom

Bootstrap for the custom folder. `synth custom` creates the directory with a subdirectory per kind, and writes a starter into each kind's folder, if empty (populated directories are skipped to persist user customizations): `instruments/lead.lua`, `patterns/lick.lua`, `effects/dark.lua`, `keyboards/qwerty.lua`, and `tunings/example.lua`. A starter from an older synth, such as `instruments/example.lua`, stays yours and keeps its name.

| folder | holds |
| --- | --- |
| `devices/` | MIDI devices, written by `synth custom` |
| [`instruments/`](./instruments) | waveform and envelope |
| [`effects/`](./effects) | filters for the summed output |
| [`keyboards/`](./keyboards) | layout and control keys |
| [`tunings/`](./tunings) | MIDI note to Hz |
| [`patterns/`](./patterns) | steps for a sequence |

`custom_dir` in `config.lua` (`synth config` opens it) defaults to `$XDG_DATA_HOME/synth/custom` (or `%APPDATA%\synth\custom`) when unset or `""`. `synth custom --path` prints it.

## synth

Every file synth runs, scenes, `config.lua`, and the files here, sees `synth` as a global, as Neovim's Lua sees `vim`; no file requires it. Every other global is strict: reading a name nothing defined is an error at its line, and assigning one is an error that says to use `local`.

A file synth plays returns `synth.scene({…})`: the tempo, the sequences it plays (`play`), and the scene's `input`, `tuning`, and `filter`.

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

An input is a note source: it plays nothing until connected. `keys:connect(lead)` routes the keyboard's notes to `lead`, connecting twice layers two instruments, and the scene lists the sources it plays from: `input = { keys }`. A scene with no `input` is played only by its sequences.

## synth.custom

Every file here is a value under `synth.custom.<kind>.<file>`: `instruments/bass.lua` is `synth.custom.instruments.bass`, run the first time a scene reads it. A name with no file is an error listing the names there are: `no instrument 'bas'; have bass`. A folder holding `init.lua` counts as a file. Every `synth custom` run, `--sync` included, rewrites `custom.lua` in synth's definitions folder with a field per file, typed by what the file returns, so the editor completes `synth.custom.devices.` and marks a misspelled name as an undefined field. A file added since the last `synth custom` run shows as unknown until the next one.

```lua
local bass = synth.custom.instruments.bass
local keystep = synth.input.midi({ device = synth.custom.devices["arturia-keystep-32"] })
keystep:connect(bass)
```

## devices

Every `synth custom` run, and `synth custom --sync`, which `synth update` runs, writes `devices/<slug>.lua` for each connected MIDI device that has no file yet, and prints each one it added. The slug is the name the device reports, lowercased, with dashes between words. A file already there is never touched, so rename or edit it freely; an unplugged device's file stays. With no MIDI system, nothing is written. `synth custom --path` writes nothing.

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

`synth custom` also writes a copy of each built-in module into `synth/`: `synth.wave` is `synth/wave.lua`, and `synth` is `synth/init.lua`. Edit a copy and it loads in place of the built-in.

`synth/.base.sha256` records the built-in each copy was written from, in `sha256sum`'s format, so `sha256sum -c .base.sha256` in `synth/` lists the copies you edited. A copy still matching its base is not used, so a newer built-in reaches you. `synth doctor` shows where each one stands.

```mermaid
stateDiagram-v2
    [*] --> unedited: synth custom
    unedited --> unedited: update refreshes the copy
    unedited --> edited: you edit the copy
    edited --> behind: update changes the built-in
    behind --> unedited: y, overwrite
    behind --> edited: n, keep yours
    behind --> behind: d, show the diff
```

- `synth update` runs `synth custom --sync` once copies exist, which refreshes unedited copies and asks about each copy that is behind.
- The question is asked only at a terminal. Elsewhere the copies that are behind are named and kept.
- Keeping yours records the new built-in as its base, so it is not asked about again until the built-in changes again.
- A copy with no record in `.base.sha256` counts as edited and is kept.

## guides

`synth custom` also writes this `README.md`, an `AGENTS.md` for coding agents, and a `globals.lua` that declares `synth` to lua-language-server, to the folder's root. They follow the same rules as the built-in copies, with their own `.base.sha256` beside them.

`.luarc.json` sets up lua-language-server for LuaJIT and loads synth's definitions folder, `$XDG_DATA_HOME/synth/meta` (or `%APPDATA%\synth\meta`). With none, `synth custom` writes it; one that does not load the folder is changed only when you agree, otherwise the line to add is printed, as `synth config` does beside `config.lua`.
