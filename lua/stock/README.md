# synth

Everything synth plays from: settings, scenes, and the modules they require. Only the language, `synth.*`, is built in.

| folder | holds |
| --- | --- |
| [`scenes/`](./scenes) | scenes, played by name |
| [`instruments/`](./instruments) | waveform and envelope |
| [`waves/`](./waves) | phase to amplitude |
| [`keyboards/`](./keyboards) | layouts |
| [`tunings/`](./tunings) | MIDI note to Hz |
| [`patterns/`](./patterns) | steps for a sequence |
| [`effects/`](./effects) | filters for the summed output |
| `devices/` | MIDI devices, written when synth first sees one |

```sh
synth tui          # scenes/default.lua
synth tui lick     # scenes/lick.lua
synth play lick
synth check lick
synth tui ./mine.lua
```

Directory location set by `SYNTH_HOME` and defaults to `$XDG_DATA_HOME/synth` (`%APPDATA%\synth` on Windows).

## edit

```sh
synth edit            # this folder
synth edit settings   # settings.lua
synth edit lick       # lick.lua
synth edit --path     # print the path instead of opening it
synth edit --restore waves/triangle   # the stock version, back
```

`settings.lua` holds this machine's settings. Uncomment a line to change it. No scene can be named `settings`.

Editor, first found: `$VISUAL`, `$EDITOR`, `editor` in `settings.lua`, `code --wait` in VS Code, `notepad` on Windows, `vi`.

## synth

Every file synth runs, scenes, `settings.lua`, and the files here, sees `synth` as a global; no file requires it. Every other global is strict: reading a name nothing defined is an error at its line, and assigning one is an error that says to use `local`.

A scene file returns `synth.scene({…})`: tempo, sequences (`play`), `input`, `tuning`, and `filter`.

Build an instrument once; it plays its notes, here a ii-V-I in C:

```lua
local lead = synth.instrument({...})
lead:note(60)

local ii = { lead:notes({ 62, 65, 69, 72 }) } -- Dm7
local V = { lead:notes({ 55, 59, 62, 65 }) } -- G7
local I = { lead:notes({ 60, 64, 67, 71 }) } -- Cmaj7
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

## files

```lua
local lead = synth.instruments.lead            -- instruments/lead.lua
local keys = synth.input.keyboard({ layout = synth.keyboards.dvorak })
local keystep = synth.input.midi({ device = synth.devices["arturia-keystep-32"] })
```

An unknown name lists the names there are: `no instrument 'bas' in instruments/; have bass, lead`. Scenes are played, never values.

Your own code can live in any file or folder: `require("chords")` is `chords.lua`, `require("helpers.chords")` is `helpers/chords.lua`.

A scene outside this folder looks beside itself first. `a.b` is `a/b.lua` or `a/b/init.lua`. A missing file is an error naming every path tried.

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

A scene with MIDI input writes `devices/<slug>.lua` for each new device it sees, and logs the file. Existing files are never touched.

`Arturia KeyStep 32` is `devices/arturia-keystep-32.lua`.

## stock files

synth writes the stock files when it creates this folder, and never writes into it unasked. A file you change is yours; a file you delete stays deleted, and whatever uses it fails naming it.

`synth doctor` lists stock files missing here, deleted or new in a later synth, each with its restore line. `synth edit --restore` fetches every missing one.

`.meta.lua` holds the editor types for `synth.*`, `settings.lua`, and the files here, rewritten when they change. `.luarc.json` points lua-language-server at it; `.gitignore` hides it.
