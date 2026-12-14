# view

Presentation only: draws data it is handed, does no work of its own.

| file | purpose |
| --- | --- |
| [`tui.rs`](./tui.rs) | drives a `Session` and draws it; [`tui/log.rs`](./tui/log.rs): the log pane's history, where it is scrolled to, and its error and warning counts |
| [`meter.rs`](./meter.rs) | level meter ballistics |
| [`scope.rs`](./scope.rs) | oscilloscope widget and trigger: a source's newest samples, held still on a rising zero crossing |
| [`spectrum.rs`](./spectrum.rs) | spectrum widget: amplitude per bin as bars on a log frequency axis |
| [`fft.rs`](./fft.rs) | the spectrum's transform, with `realfft`, run by the TUI |
| [`format.rs`](./format.rs) | command output: pretty, JSON, or TOML |
| [`report.rs`](./report.rs) | defines pretty formatting |
| [`snippet.rs`](./snippet.rs) | errors and warnings drawn under the scene line they name |
| [`table.rs`](./table.rs) | table formatting for reports |
| [`prompt.rs`](./prompt.rs) | confirmation prompt questions |
| [`diff.rs`](./diff.rs) | line diff shown by the prompt |
| [`log.rs`](./log.rs) | a JSON log event as a coloured line for `synth log` |

```mermaid
flowchart LR
    Session --> tui --> meter & scope & spectrum & fft
    Scene --> report --> table & format
    prompt --> diff
```
