//! Every environment variable dawesome reads, by name.

/// The home folder: settings.lua and every module.
pub const DAWESOME_HOME: &str = "DAWESOME_HOME";
/// Frames per callback for this run, under `--buffer`.
pub const DAWESOME_BUFFER: &str = "DAWESOME_BUFFER";
/// Where `install` puts the binary.
pub const XDG_BIN_HOME: &str = "XDG_BIN_HOME";
/// Holds fish's config; also the config folder `uninstall --purge` clears.
pub const XDG_CONFIG_HOME: &str = "XDG_CONFIG_HOME";
/// Holds the home folder, unless `DAWESOME_HOME` moves it.
pub const XDG_DATA_HOME: &str = "XDG_DATA_HOME";
/// Holds the log.
pub const XDG_STATE_HOME: &str = "XDG_STATE_HOME";
pub const HOME: &str = "HOME";
/// Windows' folder for everything dawesome writes.
pub const APPDATA: &str = "APPDATA";
/// Windows' home, used when `HOME` is not set.
pub const USERPROFILE: &str = "USERPROFILE";
pub const PATH: &str = "PATH";
/// Picks the profile `install` adds PATH to.
pub const SHELL: &str = "SHELL";
pub const VISUAL: &str = "VISUAL";
pub const EDITOR: &str = "EDITOR";
/// `vscode` in VS Code's terminal, which sets neither `VISUAL` nor `EDITOR`.
pub const TERM_PROGRAM: &str = "TERM_PROGRAM";
pub const TERM: &str = "TERM";
/// `truecolor` or `24bit` when the terminal draws `#rrggbb` as given.
pub const COLORTERM: &str = "COLORTERM";
pub const TMUX: &str = "TMUX";
/// Set and not empty: no colour.
pub const NO_COLOR: &str = "NO_COLOR";
/// What the log records, below `--log-level` and above `log.level`.
pub const RUST_LOG: &str = "RUST_LOG";
/// GitHub tokens `update` sends, in order, before asking `gh`.
pub const GITHUB_TOKENS: [&str; 2] = ["GH_TOKEN", "GITHUB_TOKEN"];
