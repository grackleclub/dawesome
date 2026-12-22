# view

Presentation only: draws data it is handed, does no work of its own.

| file | purpose |
| --- | --- |
| [`tui.rs`](./tui.rs) | the terminal UI: graph, zoom, scene menu, footer, diagnostics |
| [`meter.rs`](./meter.rs) | level meter ballistics |
| [`widgets.rs`](./widgets.rs) | reusable widgets: [`scope`](./widgets/scope.rs), [`spectrum`](./widgets/spectrum.rs), [`tuner`](./widgets/tuner.rs) |
| [`monitor.rs`](./monitor.rs) | a node's monitors, laid out to fit |
| [`node.rs`](./node.rs) | an audio node, small and large, with monitors and node settings |
| [`graph.rs`](./graph.rs) | the signal graph: nodes, edges, focus, and mute marks with dashed muted edges |
| [`pitch.rs`](./pitch.rs) | pitch detection for the tuner |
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
