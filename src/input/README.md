# input

Key presses and MIDI to note events for the instruments an input is connected to. Each input reads on its own thread and pushes straight into its ring to the audio callback.

| file | purpose |
| --- | --- |
| [`keyboard.rs`](./keyboard.rs) | `input.keyboard`: key to `Event`, octave, control keys, gating, `NAVIGATE` actions |
| [`midi.rs`](./midi.rs) | `input.midi`, the only place `midir` appears: device to port, note on and off to `Event` |
| [`audio.rs`](./audio.rs) | `input.audio`: hardware device input |
| [`events.rs`](./events.rs) | what `input.keyboard` and `input.midi` log |

```mermaid
flowchart LR
    layout["daw.input.keyboard (Lua)"] --> keymap[script::keymap] --> Keymap
    key[terminal key] --> thread[input thread] -- Stroke --> session --> Keyboard
    Keymap --> Keyboard
    Keyboard -- Event --> session -- Cmd --> ring[(rtrb ring)] --> audio
    Keyboard -- Outcome --> session
```

## layouts

[`lua/stock/keyboard/`](../../lua/stock/keyboard) ships `qwerty`, `qwertz`, `azerty`, `dvorak` and `colemak`, each on the same physical keys.

## modes

The computer keyboard is shared between playing and shortcuts, in the TUI only. MIDI plays in every mode.

| mode | entered by | keys |
| --- | --- | --- |
| `INSTRUMENT` | `i` or `enter` on a voice | the layout's notes, octave, and `esc` |
| `NAVIGATE` | `esc`, or moving focus | the layout's `navigate` table; `?` lists them |

Anything on screen that names a key is clickable and does what the key does.

## gating

How a note ends depends on whether the terminal reports key release. `dawesome doctor` says which.

| mode | when | note ends |
| --- | --- | --- |
| `Held` | release reported: Windows, or the kitty keyboard protocol | on release |
| `Fixed` | no release reported | after `gate` ms; OS autorepeat is ignored |

## midi

[`lua/input/midi.lua`](../../lua/input/midi.lua) builds an input; a scene lists it in `input` and wires it with `:connect`.

```lua
local pads = daw.input.midi({ channel = 10 }) -- device defaults to daw.input.midi.device.auto
pads:connect(drums)
```

| option | default | meaning |
| --- | --- | --- |
| `device` | `daw.input.midi.device.auto` | `auto` opens every port but system pass-throughs; `daw.input.midi.device({ name = "…" })` opens ports whose name holds that name |
| `channel` | every channel | 1 to 16 |
| `layout` | `daw.layout.piano` | each key's note: as pressed |

A missing device is not an error; the other inputs play on. `dawesome doctor` lists every port.
