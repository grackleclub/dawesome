# view

Presentation only: draws data it is handed, does no work of its own.

| file | purpose |
| --- | --- |
| [`tui.rs`](./tui.rs) | drives a `Session` and draws the screen: the tree, or in its place a maximized node's scope over its spectrum with its gain and tuner, the `debug` pane while it shows, and a one-line footer; [`tui/`](./tui): drawing, the footer (mode, the newest warning or error, which fades and flashes when an alert, and the warn and error counts), each tap's tiny monitors, keys, latency, meters, and the log pane |
| [`meter.rs`](./meter.rs) | level meter ballistics |
| [`scope.rs`](./scope.rs) | oscilloscope widget and trigger: a source's newest samples, held still on a rising zero crossing |
| [`spectrum.rs`](./spectrum.rs) | spectrum widget: amplitude per bin as bars on a log frequency axis |
| [`monitor.rs`](./monitor.rs) | tiny monitors inside tree nodes: scope, spectrum, gain, tuner; each collapses to its letter below its floor size |
| [`tree.rs`](./tree.rs) | the tree widget: the signal graph in five column bands (`in voice sum mix out`), each node a four-row box with its label on the top border, its tiny monitors on the two rows inside, and a caption on the bottom border (the keyboard's octave and last key, the sounding voice's note and Hz); its edges, forks, joins and muted marks, row numbers, and focus; labels truncate, then monitors collapse, when narrow |
| [`pitch.rs`](./pitch.rs) | the strongest period in a window of samples, by autocorrelation, and the note and cents it sounds nearest; the tuner monitor's reading, run only while a node's `t` shows |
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
    Session --> tui --> meter & scope & spectrum & fft & pitch & look & tree & monitor
    monitor --> scope & spectrum
    tree --> monitor & look
    Scene --> report --> table & format
```
