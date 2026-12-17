# src

| module | purpose |
| --- | --- |
| [`main.rs`](./main.rs) | prints a failed command's error |
| [`cli.rs`](./cli.rs) | parses a command, runs it, and prints its result; one file per command in [`cli/`](./cli) |
| [`script`](./script) | Lua in, `spec` out |
| [`spec`](./spec) | plain data every module shares; names nothing else in the crate |
| [`audio`](./audio) | the realtime path: render and device |
| [`input`](./input) | `input.*`: inputs: keyboard, midi, audio |
| [`output.rs`](./output.rs) | `output.*`: outputs: [`audio.rs`](./output/audio.rs) |
| [`session.rs`](./session.rs) | model, msg, and cmd for a live view; wires device, scene, and ring; `source.rs`: the frame sources a view reads, and their newest samples |
| [`view`](./view) | tui, reports, prompts |
| [`approx.rs`](./approx.rs) | `core` stand-ins for std float functions, shared by `audio/fx` and the view's widgets |
| [`terminal.rs`](./terminal.rs) | raw mode and key release detection |
| [`install.rs`](./install.rs) | `install`, `uninstall`, `uninstall --purge` |
| [`update.rs`](./update.rs) | `update` from GitHub releases |
| [`edit.rs`](./edit.rs) | `edit`'s notices |
| [`log.rs`](./log.rs) | `$XDG_STATE_HOME/synth/log.jsonl`, appended each session, rotated when full and pruned at start; [`read.rs`](./log/read.rs): `synth log`, interleaved with the OS audio log; [`queue.rs`](./log/queue.rs): events queued for the TUI's log pane; [`stderr.rs`](./log/stderr.rs): CLI notices on stderr |
| [`release.rs`](./release.rs) | build identity for `--version` |
| [`env.rs`](./env.rs) | every environment variable synth reads |

```mermaid
flowchart LR
    subgraph scene [scene commands]
        doctor([doctor])
        check([check])
        edit([edit])
        play([play])
        tui([tui])
        log_cmd([log])
    end
    subgraph binary [binary commands]
        install_cmd([install])
        uninstall([uninstall])
        update_cmd([update])
        version([version])
    end
    scene --> script & view
    doctor & tui --> terminal
    play --> audio & output
    tui --> session --> script & audio & input & output
    log_cmd --> log & view
    install_cmd & uninstall --> install
    update_cmd --> update --> install & release
    version --> release
```

`mlua` stays in `script`, `cpal` in `audio/device.rs`, `input/audio.rs`, and `output/audio.rs`, `crossterm` in `view` and `terminal.rs`, and `spec` depends on nothing else in the crate; [`test:separation`](../mise-tasks/test/separation) checks it.
