# input

Key presses to note events, one for each instrument the scene's keyboard is connected to (`keymap.instruments`). A layout is Lua's, checked into a `Keymap` by [`script/keymap.rs`](../script/keymap.rs); this module reads keys against it, translated by the view from its own library, and hands each `Event` back to the session, which pushes it into the ring the audio callback reads.

Keys are read on their own thread, never between redraws: the TUI lends the session's `Input` (model and ring producer) to an input thread that pushes each `Event` as soon as its key is read, and sends the draw loop a copied `Glance` of what changed. Each MIDI device's callback thread owns its own ring the same way, so no input waits on another.

| file | purpose |
| --- | --- |
| [`keyboard.rs`](./keyboard.rs) | `input.keyboard`, `Keyboard`: key to `Event`, octave shift, control keys, gating, and the `NAVIGATE` mode `Action` a key is bound to |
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

[`lua/stock/keyboard/`](../../lua/stock/keyboard) ships `qwerty`, `qwertz`, `azerty`, `dvorak` and `colemak`. Each lines its rows up on the same physical keys, so one position plays the same note in every layout, and each brings its own octave and help keys so none of them takes a note key. A layout built by `grid` keeps its template's rows as `note_rows`, which help draws as the physical keyboard; while help shows, only a help key closes it. A keyboard may replace those keys.

## modes

The computer keyboard is shared between playing and shortcuts, in the TUI only. MIDI devices play in every mode.

| mode | entered by | keys |
| --- | --- | --- |
| `INSTRUMENT` | `i` on a voice the keyboard is connected to | the layout's note, octave, and stop keys, as today |
| `NAVIGATE` | `esc`, or moving focus | shortcuts, drawn in their highlight colour |

The `NAVIGATE` keys are a layout's `navigate` table (`Keymap::navigate`): `left`, `down`, `up`, `right` move focus, `instrument` (`i`) enters `INSTRUMENT` on a focused voice, `select` (`enter`) acts on what has focus (a voice enters `INSTRUMENT`, the scene title opens its menu, the open menu picks; on anything else it posts the notice `instrument` would), `gain`, `oscilloscope`, `spectrograph` and `tuner` toggle the focused node's monitors (nothing while the title or the log has focus), `diagnostics` toggles the diagnostics pane, `verbosity` cycles the log's shown level (error, warn, info, debug, then error again; it is named on the log section's border, centred, and hides the counts it filters out), `zoom` shows the focused node in place of the graph, only a node with a monitor tap (a voice, the input heard through, the output; never the keyboard, a MIDI input, the mic, the sum or the filter, which have nothing to enlarge), `mute` (`m`) mutes or unmutes the focused voice, audio input or output (any other node ignores it, as it does while the title or the log has focus; a voice is sent all sound off and then drops its note ons from every input, note offs still passing; the output fades to silence over `buffer.mute_fade` ms (5 by default) after its monitors read it; the audio input starts muted, and its mute only draws and warns, as it is not mixed in yet; nothing carries across a scene switch), `next` (`tab`) and `previous` (`backtab`, shift and tab) focus the next or previous node with a tap in node order, wrapping and skipping the rest, and `rows[n]` focuses row n. In `INSTRUMENT`, `next` and `previous` do nothing. The moves also act on a held key's repeats; the rest act on a press only, and where the terminal cannot report release (`Fixed`), a press of the key pressed last within `autorepeat_threshold` counts as a repeat, so a held key acts once. The quit prompt takes no repeat. They are checked against each other and against the controls that act in every mode: `stop`, the page keys, `quit`, `quit_now` and `help`; never against note or octave keys, since they act only in `NAVIGATE`. A row that loses its key to another control keeps its number, so the rows after it are not renumbered.

Focus is on a node of the graph, on the scene title, or on the log while the diagnostics pane shows it. A move up off the graph's top line (`navigate.up`, or the up arrow in `INSTRUMENT`, which leaves it as any move does) focuses the scene title, drawn in the selection colour; `select` there opens the scene menu, and a move down or right returns to the node it left; a move left does nothing. A click is focus and then `select`: it focuses a node exactly as a move there does (moving off the played voice leaves `INSTRUMENT` and releases its notes), then acts as `select` would, so a click on a voice plays it and a click on the sum, the filter or the output only focuses it. Only a click on the log focuses it, which also leaves `INSTRUMENT`; the keyboard never does. The moves always go through the graph, so a move to another node takes focus back from the log, as do a click in the graph and hiding the diagnostics pane.

While a node is zoomed, `zoom` unzooms it in `NAVIGATE` from any focus; in `INSTRUMENT` its key plays its note, and `stop` (`esc`) unzooms, still counting toward its double tap. A click on `zoom` or `unzoom` toggles it in either mode. A move to another node unzooms first, then moves. The focused node's bottom border says `zoom` at its right end when it can zoom, and the zoomed node's says `unzoom`, its key in the shortcut colour; a node that cannot zoom shows no right word, and a lone left word collapses by itself. On a voice the keyboard plays, its left end says `instrument` in `NAVIGATE`, its key in the instrument colour, and the `stop` key's name (`esc`) in `INSTRUMENT`, in the navigate colour. Both words show in full when they fit, else both as their keys alone (`i`, `z`; `esc` stays whole), else neither. Nothing shows while the log or the scene title has focus.

Anything on screen that names a key is clickable, and a click does what the key does, through the same `update`: the focused node's left word (`instrument` or `esc`) and the footer's mode tab do what `instrument` or `stop` does on the focused voice, and nothing off a voice or on the title; `zoom` and `unzoom`, the footer's `diagnostics`, the log's `verbosity` and the focused node's monitor titles do what their keys do, and in `NAVIGATE` a row number focuses that row as its key does. Only the focused node colours its monitor keys, since they act on it alone. The warn and error counts, in the footer or on the log's border, and the footer's newest warning or error, open the diagnostics pane with the log focused at that level. The main pane's `? help` opens help, as the help key does. The quit prompt's `y` and `n` answer it. Help closes on its own keys, on `stop`, on a click on its close hint or the `? help` word, or on a click off its box; a box too short for all of help drops its blank lines first, then cuts after a whole row and ends on `… more`. Under help or the quit prompt nothing else acts; with the scene menu open, a click off its entries shuts it and reaches nothing under it.

The page keys scroll the shown log from anywhere; the top and end keys jump it while it has focus, and elsewhere focus the graph's first or last node, leaving `INSTRUMENT` as any move does. The mouse wheel scrolls the log while it has focus, and does nothing otherwise.

## gating

How a note ends depends on whether the terminal reports key release. `dawesome doctor` says which mode it found.

| mode | when | note ends |
| --- | --- | --- |
| `Held` | release reported: Windows, or a terminal with the kitty keyboard protocol | on release |
| `Fixed` | no release reported | after `gate` ms; a press within `autorepeat_threshold` ms of the key's last press is OS autorepeat and ignored, so a held key sounds once, then once more at the OS repeat delay |

## scene menu

The graph pane's title names the scene playing, and the zoomed node's pane's while one is. A click on the title, or `select` while the title has focus, opens a menu of `scene/`s. The menu is navigation: while it is open it takes every press, `navigate.up` and `navigate.down` move (held too, and rebound with them), the page keys move by the scenes it shows, the top and end keys go to the first and last scene, `select` or a click picks, and `stop` or a click outside the menu closes it. `quit_now` still quits; any other key does nothing, and no note plays. Picking another scene stops this one and opens it, with its own graph and monitors; the log stays.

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
