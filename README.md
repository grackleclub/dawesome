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
    subgraph in
        lua[(lua)]
        keys([keyboard])
        midi([MIDI])
        mic([audio in])
    end
    subgraph rust
        subgraph load
            script -->|validate| spec
        end
        subgraph main
            session -->|model|view
            view -->|msg|session
        end
        subgraph callback
            feed[rings, timeline] --> render
        end
    end
    subgraph out
        display([display])
        speakers([audio out])
        logs[(log.jsonl)]
    end
    lua --> script
    keys --> view
    midi -->|rtrb| feed
    mic -->|tee| session
    spec -->|keymap, config| session
    spec -->|timeline| feed
    session -->|rtrb| feed
    view --> display
    render --> speakers
    rust -->|log| logs
```

### directories

| directory | purpose |
| --- | --- |
| [`lua/`](./lua/) | Lua API: instruments, sequences, scenes, settings |
| [`src/`](./src/) | Rust crate: engine, CLI, TUI |
| [`tests/`](./tests/) | integration tests and their Lua fixtures |
| [`benches/`](./benches/) | render-path cost: instructions and time |
| [`mise-tasks/`](./mise-tasks/) | tests, lints, benches, release chores |
| [`tools/`](./tools/) | zig cc wrapper for Windows cross-builds |
