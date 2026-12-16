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

Dev runs use `target/home`; `SYNTH_HOME=~/elsewhere mise run tui` points elsewhere.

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
- events: one enum per subject; its `level()` is data, and `emit()` alone calls tracing
- tests: `assert_eq` on the events a function returns or hands the sink its caller passes, and on `level()`; never capture log output or compare message text

```
ERROR output.audio  stalled  device="Default Audio Device" buffer=32 silent_ms=200.079
```

## checklist

- [ ] changes backed by clear and concise justification
- [ ] [`RULES.md`](RULES.md) followed
- [ ] [`TERMS.md`](TERMS.md) consistently applied
- [ ] `mise bump {major|minor|patch}` versioned (as appropriate per [semver](https://semver.org))
- [ ] [`LICENSE`](LICENSE) honored
- [ ] issue or draft PR has type, label, milestone
- [ ] draft PR passes CI
- [ ] mark as _ready for review_
