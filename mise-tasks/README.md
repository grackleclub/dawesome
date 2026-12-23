# mise-tasks

Tasks long enough for their own file. Shorter ones live in [`mise.toml`](../mise.toml); `mise tasks` lists both.

| task | checks |
| --- | --- |
| [`system`](./system) | on Linux, `pkg-config` finds ALSA's headers; every task that builds for the host depends on it, so a missing system package fails with the command that installs it. Hidden from `mise tasks` |
| [`play`](./play), [`tui`](./tui) | build, sync the dev home (`target/home`) with this build's stock and link its stock files to `lua/stock/`, then play the lick sequence or open the TUI; `--release` builds optimized; the shared step is [`lib/build`](./lib/build), sourced, not a task |
| [`edit`](./edit) | links the dev home's stock files to `lua/stock/`, then opens it, `settings.lua`, or a scene in your editor, so an edit lands in the repo |
| [`purge`](./purge) | deletes the dev home and writes it fresh from this build's stock; refuses any other `DAWESOME_HOME` |
| [`test:example`](./test/example) | `dawesome check --strict` on the stock lick scene in a fresh scratch `DAWESOME_HOME` |
| [`test:separation`](./test/separation) | `mlua` only in `script`, `cpal` only in `audio/device.rs`, `input/audio.rs`, and `output/audio.rs`, and `spec` names neither |
| [`test:core`](./test/core) | `src/audio/fx/` uses `core` alone: no `std`, no std-only float methods |
| [`test:midi`](./test/midi) | MIDI input end to end through a virtual port; warns and passes where none can be made: Linux without `/dev/snd/seq`, and Windows |
| [`lint:lua`](./lint/lua) | lua-language-server on `lua/` and `tests/lua/`, under LuaJIT and Lua 5.4 |
| [`lint:lsp`](./lint/lsp) | in a DAWESOME_HOME from this build, lua-language-server flags each `tests/lua/lsp/` case and nothing else, and a headless Neovim ([`tests/nvim/lsp.lua`](../tests/nvim/lsp.lua)) gets the root, hover, and completion the annotations give |
| [`lsp:edit`](./lsp/edit) | opens that DAWESOME_HOME, at `target/lsp/`, in `$VISUAL` or `$EDITOR`, to try the annotations by hand |
| [`stock:symlink`](./stock/symlink) | symlinks the dev home's stock files, or those of a `DAWESOME_HOME` you set, to `lua/stock/` here, so tweaking them edits the repo; a file that differs is named and kept, and fails the task. `edit`, `play`, and `tui` run the same step, [`lib/stock`](./lib/stock), on the dev home, where a file that differs only warns |
| [`lint:config`](./lint/config) | `lua/config/options.lua`, when it differs from `VERSION_BASE` (default `origin/main`), names Cargo.toml's version |
| [`lint:licenses`](./lint/licenses) | every dependency is GPLv3-compatible and from crates.io |
| [`lint:ps1`](./lint/ps1) | PSScriptAnalyzer on `install.ps1` and `tests/winstall.ps1`; skipped without `pwsh`, except in CI |
| [`test:winstall`](./test/winstall) | `install.ps1` from the latest release under Windows PowerShell and PowerShell 7: install, `--version`, `update --alpha`, `update` back to stable, uninstall, nothing left; Windows only, run by `release.yml` |
| [`lint:shell`](./lint/shell) | shellcheck on every shell file task |
| [`project:update`](./project/update) | sets a PR's or issue's place on the project board after a GitHub event, looking up its item with [`item.graphql`](./project/item.graphql); run by [`project.yml`](../.github/workflows/project.yml) |
| [`notices`](./notices) | writes third-party license notices for a release |
| [`release:bump`](./release/bump) | sets the crate version one bump (`major`, `minor`, `patch`) past the latest release tag in the tree, never committed, and prints it; `--beta` sets that version's next beta instead; `--dry-run` only prints; run by `release.yml` |
| [`release:part`](./release/part) | decides whether `release.yml` releases, which part it bumps from the merged PRs' labels or a manual run's input, and which commit; refuses a manual run off main or before the latest tag |
| [`release:deploy`](./release/deploy) | starts `release.yml` on this branch, once it is pushed, to publish an alpha for testers; prints the `dawesome update --alpha <sha7>` that installs it |
| [`release:name`](./release/name) | names `release.yml`'s build: a stable or beta tag, or an alpha; run by `release.yml` |
| [`release:prune`](./release/prune) | deletes alphas whose branch is gone or older than `PRUNE_DAYS` (30), keeping stables, betas, and main's highest alpha; `--dry-run` only prints; run by `release.yml` |
| [`bench:run`](./bench/run), alias `bench` | `bench:record`, then `bench:compare` on the result it saved |
| [`bench:record`](./bench/record) | times and counts instructions for the render path and writes `benches/results/<stamp>.toml` |
| [`bench:compare`](./bench/compare) | Markdown tables of the newest result: instructions against the last on the same arch, time against the last on the same CPU |

`test:separation` and `test:core` are text checks, not compiler guarantees: they hold the module boundaries the [architecture](../RULES.md#architecture) depends on.

Each task prints a `::error title=<task>::` line when it fails, so GitHub Actions annotates the run with the task's name.

| group | runs |
| --- | --- |
| `mise run tests` | every `test:*`, network included |
| `mise run test:local` | the tests that need no network |
| `mise run lint` | every linter; any warning fails, except `lint:pedantic` |
