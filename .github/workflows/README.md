# workflows

| file | runs |
| --- | --- |
| [`test.yml`](./test.yml) | Linux always, MacOS and Windows on release |
| [`test-platform.yml`](./test-platform.yml) | Rust tests, update tests, and clippy; called by `test.yml` or dispatch |
| [`bench.yml`](./bench.yml) | benchmark on main's changes to Rust, Lua, or Cargo, committing result to `benches/results/`; called by `release.yml` |
| [`project.yml`](./project.yml) | adds collaborator PRs to [project](https://github.com/orgs/grackleclub/projects/5) |
| [`release.yml`](./release.yml) | auto-release; stable when Cargo.toml bumps to X.Y.Z, beta when it bumps to X.Y.Z-beta.N, an alpha otherwise, or of any branch run by hand (`mise run release:deploy`); prunes old alphas (`mise run release:prune`); includes checks; a bench regression blocks it unless run with `accept_regression` |

```mermaid
flowchart LR
    linux["linux: version, tests, lint"] --> test{test}
    macos["macos: test-platform"] --> test
    windows["windows: test-platform"] --> test
```

- `test` is required per ruleset, so `test` requires all platform-specific workflows to pass
- Lua, license, and version checks never vary, so they run only on Linux.
- `mise` defines CI and manual checks through [`mise-tasks`](../../mise-tasks).

## workflow settings

| variable | why |
| --- | --- |
| `MISE_JOBS: 1`, `MISE_TASK_OUTPUT: interleave` | mise prefixes parallel output with the task's label, and Actions reads `::error::` only at the start of a line |
| `MISE_WINDOWS_DEFAULT_*_SHELL_ARGS` | the tasks are bash, and mise runs them with cmd on Windows. mise ignores these in a project's `mise.toml`, so a repository cannot choose a user's shell |
| `MISE_TASK_RUN_AUTO_INSTALL: false` | `mise run` would install every tool in `mise.toml`, the Linux-only lint tools included; macOS hit GitHub's API rate limit doing so |
| `GITHUB_TOKEN` | lifts the rate limit for any API call mise still makes |
