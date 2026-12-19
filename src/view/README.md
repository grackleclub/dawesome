# view

Presentation only: draws data it is handed, does no work of its own.

| file | purpose |
| --- | --- |
| [`tui.rs`](./tui.rs) | drives a `Session`; [`tui/`](./tui): drawing, keys, latency, meters, and the log pane |
| [`meter.rs`](./meter.rs) | level meter ballistics |
| [`scope.rs`](./scope.rs) | oscilloscope widget and trigger: a source's newest samples, held still on a rising zero crossing |
| [`spectrum.rs`](./spectrum.rs) | spectrum widget: amplitude per bin as bars on a log frequency axis |
| [`fft.rs`](./fft.rs) | the spectrum's transform, with `realfft`, run by the TUI |
| [`format.rs`](./format.rs) | command output: pretty, JSON, or TOML |
| [`report.rs`](./report.rs) | each command's result and its pretty form; [`report/`](./report): one file per command |
| [`diagnostics.rs`](./diagnostics.rs) | errors and warnings drawn under the line they name, grouped and counted; the one stderr writer |
| [`table.rs`](./table.rs) | table formatting for reports |
| [`prompt.rs`](./prompt.rs) | confirmation prompt questions |
| [`log.rs`](./log.rs) | a log event as a coloured line; [`stderr`](./log/stderr.rs): log events with `-v` |

```mermaid
flowchart LR
    Session --> tui --> meter & scope & spectrum & fft
    Scene --> report --> table & format
```
