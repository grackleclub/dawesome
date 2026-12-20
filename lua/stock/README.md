# dawesome

Bootstrap for `DAWESOME_HOME`: settings, scenes, and the files they use. Each folder's README covers its kind.

```
DAWESOME_HOME/
├── settings.lua     this machine's settings
├── README.md        this guide
├── AGENTS.md        for coding agents
├── .luarc.json      lua-language-server setup
├── .meta.lua        editor types, rewritten by dawesome
├── .stock.sha256    stock files as dawesome wrote them
├── .gitignore       hides .meta.lua
├── scene/           scenes to play
├── instrument/      sound sources
├── envelope/        attack, decay, sustain, release
├── wave/            waveforms
├── slope/           curves
├── keyboard/        key layouts
├── layout/          MIDI layouts
├── temperament/     tone ratios
├── tuning/          note to Hz
├── system/          tones, naming, and theory
├── scale/           set or subset of tones
├── pattern/         reusable steps
├── effect/          output filters
└── device/          MIDI devices
```

`DAWESOME_HOME` defaults to `$XDG_DATA_HOME/dawesome` (or `%APPDATA%\dawesome`) when unset. `dawesome edit --path` prints it.

## edit

```sh
dawesome edit            # this folder
dawesome edit settings   # settings.lua
dawesome edit lick       # scene/lick.lua
dawesome edit instrument/morph   # instrument/morph.lua
dawesome edit --path     # print the path instead of opening it
dawesome edit --sync     # add, replace, or remove stock files; rewrite an outdated settings.lua
dawesome edit --sync -n  # say what --sync would change, write nothing
dawesome edit --restore wave/triangle   # the stock version, back; yours kept as .bak
dawesome edit --restore  # every stock file back; asks before replacing yours
dawesome edit --restore -n   # say what --restore would change, write nothing
```

`settings.lua` holds this machine's settings. Uncomment a line to change it. No scene can be named `settings`.

Editor, first found: `$VISUAL`, `$EDITOR`, `editor` in `settings.lua`, `code --wait` in VS Code, `notepad` on Windows, `vi`.

## daw

Every file dawesome runs, scenes, `settings.lua`, and the files here, sees `daw` as a global, as Neovim's Lua sees `vim`; no file requires it. Every other global is strict: reading a name nothing defined is an error at its line, and assigning one is an error that says to use `local`.

## daw.wave, daw.instrument, …

Each file here is a preset: `instrument/bass.lua` is `daw.instrument.bass`, run on first read. A folder with an `init.lua` counts as a file. Scenes are played, never presets. A preset can't share a builder's name: `temperament/equal.lua` would clash with `daw.temperament.equal`.

`.meta.lua` holds editor definitions for these files: `daw.device.` completes, and a misspelled name is flagged. dawesome rewrites it when a file is added or removed.

## daw.log

```lua
daw.log.info("cutoff", { hz = 800 })            -- a message, then optional fields
daw.log.warn("no tuning for this key", { key = 61 })
```

| level | for | `dawesome check` |
| --- | --- | --- |
| `error` | fatal error blocks continuation | shown, fails |
| `warn` | it works, but probably not as meant | shown; fails with `--strict` |
| `info` | the narrative; `print` is `info` | shown |
| `debug` | the inner workings | shown with `-v` |

Every level goes to the log: `dawesome log`.

## require

`require` finds files beside the scene, then the files here: `a.b` is `a/b.lua` or `a/b/init.lua`. Nothing resolves from the shell's working directory or the system's Lua folders. Your own code can live in any file or folder: `require("helpers.chords")` is `helpers/chords.lua`.

`daw` and `daw.*` are built in; no file replaces them.

```mermaid
flowchart TD
    require["require(name)"] --> builtin{daw or daw.*?}
    builtin -- yes --> embedded[the built-in]
    builtin -- no --> song[the scene's folder]
    song -- not found --> home[DAWESOME_HOME]
    home -- not found --> error[error naming every file tried]
```

## stock files

dawesome writes the stock files when it creates this folder, and records each one's hash in `.stock.sha256` (`sha256sum -c .stock.sha256` checks them). A file you change is yours. A default (an osc's wave, an envelope's fields, a keyboard's layout, a scene's tuning) uses dawesome's built-in copy when its file is missing, and warns.

`dawesome edit --sync` brings the stock files up to date. `dawesome update` runs it, and lists what changed.

| file here | sync |
| --- | --- |
| missing: deleted, or new in a later release | added |
| as dawesome wrote it, and stock changed | replaced |
| as dawesome wrote it, and stock dropped it | removed |
| changed by you, and stock changed | kept, with a warning |
| changed by you, and stock dropped it | kept, with a warning; yours from then on |
| not in `.stock.sha256` | never touched |

A folder with no `.stock.sha256` gets one on its next sync: each file that matches stock is recorded, and each that differs is kept, with a warning.

When your `settings.lua` lacks options a later release added, `--sync` writes it again: each option you set, with your value, and every other one commented out at its default. `settings.lua` holds only values, so comments, locals, and expressions of yours are not kept, only the values they give. The file it replaces is kept as `settings.lua.bak`, and the new one keeps its permissions. A `settings.lua` you cannot write, or one that would not load the same once rewritten, is left as it is, with a warning. `-n` (`--dry-run`) lists what would change and writes nothing.

`dawesome edit --restore` takes the current stock version: one file by name, or every stock file, asking before it overwrites one you changed (`--yes` skips the question). Each file it replaces is kept beside it, as `wave/triangle.lua.bak`, and `-n` (`--dry-run`) lists what it would change. Your own files are never touched.

## guides

The stock files include these READMEs, an `AGENTS.md` for coding agents, and a `.gitignore` that hides `.meta.lua`.

`.luarc.json` sets up lua-language-server for LuaJIT and loads dawesome's definitions from `.meta.lua`. `dawesome edit` writes it when missing. An existing one without `.meta.lua` changes only on a yes; otherwise the line to add is printed.
