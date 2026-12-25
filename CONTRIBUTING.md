# contributing

## requirements

### mise

Install `mise-en-place`: https://mise.jdx.dev/ 

### linux
```sh
sudo apt install libasound2-dev pkg-config build-essential
```

## development

### validation
```sh
mise run doctor
```

### play
```sh
mise tui        # live from the keyboard
mise play       # default sequence sound
```

Dev runs use `target/home`, whose stock files `mise run edit`, `play`, and `tui` link to `lua/stock/`, so editing one edits the repo; `DAWESOME_HOME=~/elsewhere mise run tui` points elsewhere and links nothing.

`settings.lua` is the one file there that is not a link: dawesome writes it from `lua/config/options.lua`. To change a default, either edit that file, or set the value in `target/home/settings.lua`, try it, and run `mise run settings:promote`, which makes each value that file sets the default in `lua/config/options.lua`.

### test
Local:
```sh
mise run test:local
```

Everything (local, E2E, etc.):
```sh
mise tests
```

Tests compare variants and their values, never message or error text. A diagnostic or error's wording lives only in its `Display`.

```rust
assert_eq!(report.diagnostics[0].kind, DiagnosticKind::ReleaseZero);
```

### lint
```sh
mise lint
```

### logging

- target: the subject, set on every event: `output.audio`, `input.midi`, `script`, `edit`
- message: the event, a word or two; no subject, no numbers
- fields: all data; times as `_ms` numbers to three decimals
- events: typed functions in each subsystem's `events.rs`, such as `events::stalled(stream, device, buffer, silent)`; the level and wording live there
- decisions: logic returns typed values, and its caller logs them
- tests: assert results and decisions, never logs; only the log queue tests its own events

```rust
// src/audio/events.rs
pub(crate) fn stalled(stream: StreamName, device: &str, buffer: u32, silent: Duration) {
    at_stream!(
        error,
        stream,
        device,
        buffer,
        silent_ms = ms(silent),
        "stalled"
    );
}
```

```
ERROR output.audio  stalled  device="Default Audio Device" buffer=32 silent_ms=200.079
```

## checklist

- [ ] changes backed by clear and concise justification
- [ ] [`RULES.md`](RULES.md) followed
- [ ] [`TERMS.md`](TERMS.md) consistently applied
- [ ] `mise run release:bump {major|minor|patch}` to release on merge, as appropriate per [semver](https://semver.org); unbumped merges are dev builds
- [ ] [`LICENSE`](LICENSE) honored
- [ ] issue or draft PR has type, label, milestone
- [ ] draft PR passes CI
- [ ] mark as _ready for review_
