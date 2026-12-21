# input

Key presses to note events, one for each instrument the scene's keyboard is connected to (`keymap.instruments`). A layout is Lua's, checked into a `Keymap` by [`script/keymap.rs`](../script/keymap.rs); this module reads keys against it, translated by the view from its own library, and hands each `Event` back to the session, which pushes it into the ring the audio callback reads.

Keys are read on their own thread, never between redraws: the TUI lends the session's `Input` (model and ring producer) to an input thread that pushes each `Event` as soon as its key is read, and sends the draw loop a copied `Glance` of what changed. Each MIDI device's callback thread owns its own ring the same way, so no input waits on another.

| file | purpose |
| --- | --- |
| [`keyboard.rs`](./keyboard.rs) | `input.keyboard`, `Keyboard`: key to `Event`, octave shift, control keys, gating |
| [`midi.rs`](./midi.rs) | `input.midi`, the only place `midir` appears: device to port, note on and off to `Event` by channel |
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

[`lua/stock/keyboard/`](../../lua/stock/keyboard) ships `qwerty`, `qwertz`, `azerty`, `dvorak` and `colemak`. Each lines its rows up on the same physical keys, so one position plays the same note in every layout, and each brings its own octave and help keys so none of them takes a note key. A keyboard may replace those keys.

## gating

How a note ends depends on whether the terminal reports key release. `dawesome doctor` says which mode it found.

| mode | when | note ends |
| --- | --- | --- |
| `Held` | release reported: Windows, or a terminal with the kitty keyboard protocol | on release |
| `Fixed` | no release reported | after `gate` ms; a press within `autorepeat_threshold` ms of the key's last press is OS autorepeat and ignored, so a held key sounds once, then once more at the OS repeat delay |

## scene menu

The box atop `dawesome tui` names the scene playing. `layout.scene` (`ctrl-s`) or a click on the box opens a menu of the home folder's `scene/`, which takes each press whole, as the quit prompt does: up and down (or `k` and `j`) move, enter switches, esc or `layout.scene` closes it, and `layout.quit_now` still quits. A click on a scene switches to it, and a click off the menu closes it. A release still ends its note. Switching loads the new scene first, so one that fails leaves the old one playing and its error in the log; once it loads, the old session stops and the new one opens the devices again.

## midi

[`lua/input/midi.lua`](../../lua/input/midi.lua) builds an input; a scene lists it in `input` and wires it with `:connect`.

```lua
local pads = daw.input.midi({ channel = 10 }) -- device defaults to daw.input.midi.device.auto
pads:connect(drums)
```

| option | default | meaning |
| --- | --- | --- |
| `device` | `daw.input.midi.device.auto` | `auto` opens every port that is not a system pass-through (Linux's `Midi Through`, macOS's `IAC Driver` and `Network Session`); `daw.input.midi.device({ name = "…" })` opens every port whose name holds that name |
| `channel` | every channel | 1 to 16 |
| `layout` | `daw.layout.piano` | each key's note: as pressed |

A device opens every port it has, once however many inputs name it, and each port has its own buffer ring into the audio callback. A missing device is not an error: the other inputs play on. A missing named device shows `midi: {device} not found` on the status line; a missing `auto` shows nothing, so the default scene, which lists an `auto` input beside the keyboard, is quiet without a controller. A found device shows `midi {device}`, or `midi {n} ports` when `auto` opens more than one. `dawesome doctor` lists every port, marking pass-throughs and the ports `auto` opens. Note on, note off, and note on at velocity 0 play, at the controller's velocity; active sensing and every other message are ignored. Each message is stamped as it arrives, and its time to the ring shows as the `midi` latency row, apart from the keyboard's `input`.
