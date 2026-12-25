# spec

Plain data between [`script`](../script) and [`audio`](../audio). Names no other crate module, no `mlua`, no `cpal`.

| file | purpose |
| --- | --- |
| [`scene.rs`](./scene.rs) | `Scene`: full loaded session |
| [`instrument.rs`](./instrument.rs) | `Instrument` and its checks, `Event`, `Timeline`, `Freqs` |
| [`keymap.rs`](./keymap.rs) | key to note |
| [`effect.rs`](./effect.rs) | one entry of a scene's `effects`: a filter, or the text of a `daw.dsp` file; and its report |
| [`filter.rs`](./filter.rs) | filter request and its report |
| [`diagnostic.rs`](./diagnostic.rs) | warnings raised while baking |
| [`config.rs`](./config.rs) | machine settings |

```mermaid
classDiagram
    Scene *-- Timeline
    Scene *-- Keymap
    Scene *-- Filter
    Scene *-- Freqs
    Scene *-- Names
    Scene *-- Report
    Timeline *-- Instrument
    Timeline *-- Event
    Report *-- Diagnostic
```
