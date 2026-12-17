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
    subgraph rust
        subgraph input
            keyboard
            midi
            mic[audio]
        end
        subgraph output ["output::audio"]
            subgraph audio-thread
                live["Feed::Live (rings)"] --> render
                timeline[Feed::Timeline] --> render
            end
        end
        script -->|validate| spec
        script -->|"sequence (feed.rs)"| timeline
        spec -->|keymap| keyboard
        spec -->|config| session
        view -->|msg| session
        view -->|read| session
        session <-->|"stroke, event"| keyboard
        session -->|keyboard ring| live
        midi -->|own ring| live
        mic -->|tee| session
        log -->|queue| view
    end
    subgraph hardware
        keys[keyboard]
        midi_in[MIDI]
        audio_in[audio in]
        audio_out[audio out]
        display
    end
    lua[(lua)] --> script
    keys --> view
    midi_in --> midi
    audio_in --> mic
    view -->|draw| display
    render --> audio_out
    log --> file[(log.jsonl)]
```

### directories

```
.
├── lua/          Lua API: instruments, sequences, scenes, settings
├── src/          Rust crate: engine, CLI, TUI
├── tests/        integration tests and their Lua fixtures
├── benches/      render-path cost: instructions and time
├── mise-tasks/   tests, lints, benches, release chores
└── tools/        zig cc wrapper for Windows cross-builds
```

[`lua/`](./lua/README.md), [`src/`](./src/README.md), [`tests/`](./tests/), [`benches/`](./benches/README.md), [`mise-tasks/`](./mise-tasks/README.md), [`tools/`](./tools/)
