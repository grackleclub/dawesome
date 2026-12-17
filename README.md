# synth
![GitHub Release](https://img.shields.io/github/v/release/turkosaurus/synth)
[![ci](https://github.com/turkosaurus/synth/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/turkosaurus/synth/actions/workflows/release.yml)

_Lua-defined, Rust-driven synthesizer and sequencer_

## about

A real-time Rust digital instrument and audio workstation configured and composed with Lua.
- Design principles: [`RULES.md`](RULES.md)
- Development: [`CONTRIBUTING.md`](CONTRIBUTING.md)
- Roadmap: [project](https://github.com/users/turkosaurus/projects/4/views/1)

## installation

Linux[^requires]/MacOS auto-install: [`install.sh`](./install.sh)
```sh
curl -fsSL https://raw.githubusercontent.com/turkosaurus/synth/main/install.sh | bash
```
Windows auto-install: [`install.ps1`](./install.ps1)
```powershell
irm https://raw.githubusercontent.com/turkosaurus/synth/main/install.ps1 | iex
```

[^requires]: requires `GLIBC_2.34+`


## usage

Open TUI from the terminal:
```sh
synth tui
```

Edit settings:
```sh
synth edit settings
```

> [!TIP]
> Input and output buffers are defined by `buffer.size`, defaulting to `0` (automatically grabs the device's default).
>
> Try specifying the lowest value that runs without error (`128` is often ideal) to reduce latency to acceptable responsiveness (<10ms).
> Re-establish crashed devices with a larger buffer when `buffer.fallback` is true.

Uninstall and purge:
```sh
synth uninstall --purge
```

### components

```mermaid
flowchart LR
    lua[(lua)] --> script
    subgraph rust
        script -->|validate| spec
        spec -->|keymap| input
        spec --> |config| session
        input -->|event| session
        view -->|msg| session
        view -->|read| session
        session -->|play| events
        spec -->|sequence| events
        subgraph audio-thread
            events --> render
        end
    end
    subgraph hardware
        controller["controller (keyboard, MIDI)"]
        output
        display
    end
    controller --> input
    view -->|draw| display
    render --> output
```

details: [`lua`](./lua), [`script`](./src/script), [`spec`](./src/spec), [`input`](./src/input), [`output`](./src/output.rs), [`session`](./src/session.rs), [`audio`](./src/audio), [`view`](./src/view), or [`src`](./src)

