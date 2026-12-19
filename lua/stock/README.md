# synth

Bootstrap for `SYNTH_HOME`: settings, scenes, and the files they use. Each folder's README covers its kind.

```
SYNTH_HOME/
├── settings.lua     this machine's settings
├── README.md        this guide
├── AGENTS.md        for coding agents
├── .luarc.json      lua-language-server setup
├── .meta.lua        editor types, rewritten by synth
├── .gitignore       hides .meta.lua
├── scene/           scenes to play
├── instrument/      sound sources
├── envelope/        attack, decay, sustain, release
├── wave/            waveforms
├── slope/           curves
├── keyboard/        key layouts
├── tuning/          note to Hz
├── pattern/         reusable steps
├── effect/          output filters
└── device/          MIDI devices
```

`SYNTH_HOME` defaults to `$XDG_DATA_HOME/synth` (or `%APPDATA%\synth`) when unset. `synth edit --path` prints it.

## edit

```sh
synth edit            # this folder
synth edit settings   # settings.lua
synth edit lick       # scene/lick.lua
synth edit instrument/morph   # instrument/morph.lua
synth edit --path     # print the path instead of opening it
synth edit --sync     # add missing stock files; rewrite an outdated settings.lua
synth edit --sync -n  # say what --sync would change, write nothing
synth edit --restore wave/triangle   # the stock version, back
synth edit --restore  # every stock file back; asks before replacing yours
```

`settings.lua` holds this machine's settings. Uncomment a line to change it. No scene can be named `settings`.

Editor, first found: `$VISUAL`, `$EDITOR`, `editor` in `settings.lua`, `code --wait` in VS Code, `notepad` on Windows, `vi`.

## synth

Every file synth runs, scenes, `settings.lua`, and the files here, sees `synth` as a global, as Neovim's Lua sees `vim`; no file requires it. Every other global is strict: reading a name nothing defined is an error at its line, and assigning one is an error that says to use `local`.

## synth.wave, synth.instrument, …

Each file here is a preset: `instrument/bass.lua` is `synth.instrument.bass`, run on first read. A folder with an `init.lua` counts as a file. An unknown name errors with the names there are: `no instrument 'bas' in instrument/; have bass`. Scenes are played, never presets. A builder's own fields come first: `synth.tuning.equal` is the builder, and a `tuning/equal.lua` fails to load, named.

`.meta.lua` holds editor definitions for these files: `synth.device.` completes, and a misspelled name is flagged. synth rewrites it when a file is added or removed.

## synth.log

```lua
synth.log.info("cutoff", { hz = 800 })            -- a message, then optional fields
synth.log.warn("no tuning for this key", { key = 61 })
```

| level | for | `synth check` |
| --- | --- | --- |
| `error` | fatal error blocks continuation | shown, fails |
| `warn` | it works, but probably not as meant | shown; fails with `--strict` |
| `info` | the narrative; `print` is `info` | shown |
| `debug` | the inner workings | shown with `-v` |

Every level goes to the log: `synth log`.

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

synth writes the stock files when it creates this folder. A file you change is yours. A default (an osc's wave, an envelope's fields, a keyboard's layout, a scene's tuning) uses synth's built-in copy when its file is missing, and warns.

`synth edit --sync` adds every stock file missing here, deleted or new in a later synth. It never replaces a stock file. `synth update` runs it.

When your `settings.lua` lacks options a later synth added, `--sync` writes it again: each option you set, with your value, and every other one commented out at its default. `settings.lua` holds only values, so comments, locals, and expressions of yours are not kept, only the values they give. The file it replaces is kept as `settings.lua.bak`, and the new one keeps its permissions. A `settings.lua` you cannot write, or one that would not load the same once rewritten, is left as it is, with a warning. `-n` (`--dry-run`) lists what would change and writes nothing.

`synth edit --restore` replaces: one file by name, or every stock file, asking before it overwrites one you changed (`--yes` skips the question). Your own files are never touched.

## guides

The stock files include these READMEs, an `AGENTS.md` for coding agents, and a `.gitignore` that hides `.meta.lua`.

`.luarc.json` sets up lua-language-server for LuaJIT and loads synth's definitions from `.meta.lua`. `synth edit` writes it when missing. An existing one without `.meta.lua` changes only on a yes; otherwise the line to add is printed.
