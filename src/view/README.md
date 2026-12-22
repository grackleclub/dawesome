# view

Presentation only: draws data it is handed, does no work of its own.

| file | purpose |
| --- | --- |
| [`tui.rs`](./tui.rs) | a `Screen` that keeps the terminal and the log pane while one `Session` after another plays in it, and draws each: the graph, or in its place the focused node drawn large, in a pane titled with the scene picker, whose menu drops over the graph to switch scenes; and the `diagnostics` pane while it shows. The footer lies along the lowest pane's bottom border. [`tui/`](./tui): drawing, the footer (a tab with the mode in its colour, and in `INSTRUMENT` the voice and its octave; the newest notice, warning or error, which fades and flashes when an alert; the warn and error counts near the right corner; and after them `diagnostics` with its key, always, so the pane can be found; a narrow border cuts the message first, then the voice, then `diagnostics`), each tap's monitor data, keys, latency, meters, and the log pane (its border lists the counts at the shown level, which it names centred) |
| [`meter.rs`](./meter.rs) | level meter ballistics |
| [`widgets.rs`](./widgets.rs) | widgets that name nothing of the crate, only `core`, `alloc`, and ratatui, so another program or an embedded display can take them as they are: [`scope`](./widgets/scope.rs), the oscilloscope and its trigger, a source's newest samples held still on a rising zero crossing; [`spectrum`](./widgets/spectrum.rs), amplitude per bin as bars on a log frequency axis; [`tuner`](./widgets/tuner.rs), a pitch reading (note, octave and signed cents, then its Hz) right-aligned on one line, or `—` |
| [`monitor.rs`](./monitor.rs) | the monitors a node draws across whatever area it gives them: gain (a bar two cells wide; below the meter floor, a thin one in the `NAVIGATE` colour), oscilloscope, spectrograph, tuner (note and Hz on one line); clipped when small |
| [`node.rs`](./node.rs) | one node at two sizes: small, a box as tall as the monitors it shows, the gain's name over a bar down its left, then stacked to the right the oscilloscope's and spectrograph's names each over two rows of graph and the tuner's name beside its reading; or its own rows, each a key at the left and a value at the inner right edge, the value cut from its left when a row cannot fit (the keyboard's `gate`, `release` or `repeat`, its signed `oct`, then a row per held note, newest first, its key and note name, as many rows as the most voices any instrument it plays has, capped by `tui.keyboard.notes`, every row a note, the bottom row dimmed only while every row is full and there is more than one, and the notes past the rows counted dim as `+n more` at the right end of its bottom border, left off when the box is too narrow; a MIDI input's device; how many the sum mixes; a filter's `cutoff`, `res`, and `gain` in signed dB on a bell or shelf, under a title naming its kind in words, `low shelf`); large, when zoomed, each monitor in its own titled box, gain down the left, the oscilloscope over the spectrograph over a short tuner |
| [`graph.rs`](./graph.rs) | the graph widget: the signal graph in five column bands (`in voice sum mix out`, unlabelled; an empty one takes only its gaps), each node a small [`node`](./node.rs) and each line as tall as its tallest; its edges, forks and joins, a muted node's edges dim and dashed (solid where a live edge shares the cell), the mute key at a voice's, the audio input's or the output's exit (on its right border where its edge leaves, halfway down without one: red while muted, else in the shortcut colour while focused), row numbers, and focus: the focused node's whole border in the mode's colour, and its label reversed in it; labels truncate when that makes it fit, and it clips when nothing does, a box cut by the edge drawn open there with `›` on a right cut |
| [`pitch.rs`](./pitch.rs) | the strongest period in a window of samples, by autocorrelation, between `tui.monitor.tuner_low` and `tuner_high` (25 Hz to 2 kHz by default; the window grows past 4096 samples when two periods of the lowest need it), and the note and cents it sounds nearest; the tuner monitor's reading, run only while a node's `t` shows |
| [`fft.rs`](./fft.rs) | the spectrum's transform, with `realfft`, run by the TUI |
| [`format.rs`](./format.rs) | command output: pretty, JSON, or TOML |
| [`report.rs`](./report.rs) | each command's result and its pretty form; [`report/`](./report): one file per command |
| [`diagnostics.rs`](./diagnostics.rs) | errors and warnings drawn under the line they name, grouped and counted; the one stderr writer |
| [`table.rs`](./table.rs) | table formatting for reports |
| [`prompt.rs`](./prompt.rs) | confirmation prompt questions |
| [`log.rs`](./log.rs) | a log event as a coloured line; [`stderr`](./log/stderr.rs): log events with `-v` |
| [`look.rs`](./look.rs) | the TUI's marks and colours for a session, its colours read from `settings.lua` |

```mermaid
flowchart LR
    Session --> tui --> meter & widgets & fft & pitch & look & graph & node
    node --> monitor
    monitor --> widgets
    graph --> node & look
    Scene --> report --> table & format
```
