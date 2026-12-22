# dawesome
![GitHub Release](https://img.shields.io/github/v/release/grackleclub/dawesome)
[![ci](https://github.com/grackleclub/dawesome/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/grackleclub/dawesome/actions/workflows/release.yml)

_Lua-defined, Rust-driven synthesizer and sequencer_

## about

A real-time Rust digital instrument and audio workstation configured and composed with Lua.
- Design principles: [`RULES.md`](RULES.md)
- Development: [`CONTRIBUTING.md`](CONTRIBUTING.md)
- Dictionary: [`TERMS.md`](TERMS.md)
- Roadmap: [project](https://github.com/orgs/grackleclub/projects/5/views/1)

## installation

Linux[^requires]/MacOS auto-install: [`install.sh`](./install.sh)
```sh
curl -fsSL https://raw.githubusercontent.com/grackleclub/dawesome/main/install.sh | bash
```
Windows auto-install: [`install.ps1`](./install.ps1)
```powershell
irm https://raw.githubusercontent.com/grackleclub/dawesome/main/install.ps1 | iex
```

[^requires]: requires `GLIBC_2.34+`


## usage

Open TUI from the terminal (bare `dawesome` does the same):
```sh
dawesome tui
```
Select a `scene/` with `ctrl-s` to reconfigure with alternate settings.

Edit settings:
```sh
dawesome edit settings
```

> [!TIP]
> *Optimize for your hardware.*
> 
> Input and output buffers are defined by `buffer.size`, defaulting to `0` (automatically grabs the device's default). Try `buffer.size = 128`, or the lowest value that runs error-free and with acceptable responsiveness (<10ms).
> 
> Try a size for one run without editing settings, with the flag or its environment variable (the flag wins, then the variable, then `buffer.size`; each is held to `buffer.max`):
> ```sh
> dawesome --buffer 128
> DAWESOME_BUFFER=128 dawesome play scene/lick
> ```
> 
> Crashed devices re-establish if `buffer.fackback` is true, scaled up by `buffer.fallback_factor` unless `buffer.fixed` is true.

Edit instruments:
```sh
dawesome edit instrument/morph
```
```lua
local function rise_and_fall(phase)
	return (1 - math.cos(2 * math.pi * phase)) / 2
end

return daw.instrument({
	name = "morph",
	oscillator = daw.osc({
		waveforms = { daw.wave.saw, daw.wave.sine },
		position = 0,
		position_mod = daw.lfo({ wave = rise_and_fall, rate = 0.4, depth = 1 }),
	}),
	envelope = daw.envelope({ attack = 10, release = 400 }),
})
```

View logs in realtime from another window:
```sh
dawesome log --follow
```

View log report folder (attach to bug report):
```sh
dawesome log --show
```

Uninstall and purge:
```sh
dawesome uninstall --purge
```

### components

| directory | purpose |
| --- | --- |
| [`lua/`](./lua/) | Lua API: instruments, sequences, scenes, settings |
| [`src/`](./src/) | Rust crate: engine, CLI, TUI |
| [`tests/`](./tests/) | integration tests and their Lua fixtures |
| [`benches/`](./benches/) | render-path cost: instructions and time |
| [`mise-tasks/`](./mise-tasks/) | tests, lints, benches, release chores |
| [`tools/`](./tools/) | zig cc wrapper for Windows cross-builds |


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
            feed[timeline] --> render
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
