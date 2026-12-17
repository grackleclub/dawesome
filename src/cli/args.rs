use clap::{CommandFactory, Parser, Subcommand};
use std::path::PathBuf;

use synth::spec::Severity;
use synth::view::format::Format;
use synth::{release, update};

/// synth | rust+luaJIT terminal synthesizer
#[derive(Parser)]
#[command(
    version = release::VERSION,
    disable_help_flag = true,
    disable_version_flag = true
)]
pub(super) struct Args {
    #[command(subcommand)]
    pub(super) command: Commands,
    /// print help
    #[arg(short, long, global = true, action = clap::ArgAction::Help)]
    help: Option<bool>,
    /// print the version
    #[arg(short = 'V', long, action = clap::ArgAction::Version)]
    version: Option<bool>,
    #[command(flatten)]
    pub(super) format: FormatArgs,
    /// also show debug: in reports and on stderr
    #[arg(short, long, global = true)]
    pub(super) verbose: bool,
    /// sets minimum level: debug, info, warn, or error.
    /// precedence: --log-level, RUST_LOG, settings.lua::log.level
    #[arg(long, global = true, value_parser = severity)]
    pub(super) log_level: Option<Severity>,
}

fn severity(text: &str) -> Result<Severity, String> {
    let all = [
        Severity::Debug,
        Severity::Info,
        Severity::Warn,
        Severity::Error,
    ];
    all.into_iter()
        .find(|severity| severity.name() == text)
        .ok_or_else(|| "expected debug, info, warn, or error".to_string())
}

/// How a command prints its result on stdout; neither is the human format,
/// and a command with no result, as `play` and `tui`, ignores them.
/// [`FormatArgs::format`] rejects both: clap does not check a group or a
/// conflict between a global arg given before the command and one after it.
#[derive(clap::Args)]
pub(super) struct FormatArgs {
    /// print the result as JSON
    #[arg(long, global = true)]
    json: bool,
    /// print the result as TOML
    #[arg(long, global = true)]
    toml: bool,
}

impl FormatArgs {
    /// The format given, or `Pretty` for none;
    /// both exit as any other usage error does.
    pub(super) fn format(&self) -> Format {
        match (self.json, self.toml) {
            (false, false) => Format::Pretty,
            (true, false) => Format::Json,
            (false, true) => Format::Toml,
            (true, true) => Args::command()
                .error(
                    clap::error::ErrorKind::ArgumentConflict,
                    "give --json or --toml, not both",
                )
                .exit(),
        }
    }
}

#[derive(Subcommand)]
pub(super) enum Commands {
    /// Diagnose the environment, settings, and stock files
    Doctor,
    /// Lint a scene without touching the terminal, for scripts and CI
    Check {
        /// scene to lint: a file, or the name of one in SYNTH_HOME's scenes/
        path: PathBuf,
        /// sample rate to bake at; envelope lengths depend on it
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
    /// Play a scene's sequences through the default output device; a name
    /// with no file is a scene in SYNTH_HOME's scenes/
    Play { path: PathBuf },
    /// Play live from the keyboard; without a path, scenes/default.lua; a
    /// name with no file is a scene in SYNTH_HOME's scenes/
    Tui { path: Option<PathBuf> },
    /// Open SYNTH_HOME, settings.lua, or a scene in your editor; first
    /// creates SYNTH_HOME with the stock files, or settings.lua, if missing
    Edit {
        /// `settings`, or a scene; none opens the folder
        name: Option<PathBuf>,
        /// print the path instead of opening it; writes nothing
        #[arg(long, conflicts_with = "sync")]
        path: bool,
        /// create SYNTH_HOME if needed and refresh .meta.lua, open nothing;
        /// `update` runs this
        #[arg(long, conflicts_with = "name")]
        sync: bool,
        /// write back the stock version of NAME, as `waves/triangle`, or
        /// every missing stock file; open nothing
        #[arg(
            long,
            value_name = "NAME",
            num_args = 0..=1,
            default_missing_value = "",
            conflicts_with_all = ["name", "path", "sync"]
        )]
        restore: Option<String>,
        /// add newer options to an out-of-date settings.lua, or replace a
        /// file `--restore` names, without asking
        #[arg(long)]
        yes: bool,
    },
    /// Copy this binary to $XDG_BIN_HOME, or ~/.local/bin
    Install {
        /// leave PATH alone; print how to add it
        #[arg(long)]
        no_modify_path: bool,
    },
    /// Remove this binary and its PATH line
    Uninstall {
        /// also remove synth's config, data, and state folders:
        /// SYNTH_HOME wherever it is, and the log.
        /// Asks first; declined, it asks whether to remove the binary alone
        #[arg(long)]
        purge: bool,
        /// remove the folders without asking
        #[arg(long, requires = "purge")]
        yes: bool,
    },
    /// Install the latest build of a release channel from GitHub
    Update {
        #[command(flatten)]
        channel: ChannelArgs,
        /// download, verify, and unpack the build, but leave this binary
        #[arg(long)]
        dry_run: bool,
    },
    /// Print the version, as --version does
    Version,
    /// Write synth's log interleaved with the OS audio log, oldest first, to
    /// report.jsonl beside the log
    Log(LogArgs),
}

/// What `synth log` reads, and where it writes.
#[derive(clap::Args)]
pub(super) struct LogArgs {
    /// print events as they come, from now; with --since, first the history
    /// from then
    #[arg(short, long)]
    pub(super) follow: bool,
    /// start here: 3h, 1h30m, 2d, or 2026-12-15T10:00:00Z; default: the log's
    /// first event, or now with --follow
    #[arg(long, value_name = "TIME", value_parser = time)]
    pub(super) since: Option<i64>,
    /// end here: 10m, or 2026-12-15T10:00:00Z; default: the log's last
    /// event, or none with --follow
    #[arg(long, value_name = "TIME", value_parser = time)]
    pub(super) until: Option<i64>,
    /// leave out PipeWire and pipewire-pulse (Linux)
    #[arg(long)]
    pub(super) no_pipewire: bool,
    /// leave out WirePlumber (Linux)
    #[arg(long)]
    pub(super) no_wireplumber: bool,
    /// leave out the kernel's sound lines (Linux)
    #[arg(long)]
    pub(super) no_kernel: bool,
    /// leave out CoreAudio (macOS)
    #[arg(long)]
    pub(super) no_coreaudio: bool,
    /// write here instead of report.jsonl beside the log; - is stdout
    #[arg(long, value_name = "PATH")]
    pub(super) out: Option<PathBuf>,
}

fn time(text: &str) -> Result<i64, String> {
    let now = jiff::Timestamp::now().as_microsecond();
    synth::log::read::bound(text, now).ok_or_else(|| {
        "expected a duration ago, as 3h, or RFC 3339, as 2026-12-15T10:00:00Z".into()
    })
}

/// At most one channel; none means stable.
#[derive(clap::Args)]
#[group(multiple = false)]
pub(super) struct ChannelArgs {
    /// the latest release (default)
    #[arg(long)]
    stable: bool,
    /// the latest beta while it is newer than stable, else dev
    #[arg(long)]
    beta: bool,
    /// the newest dev build, or the one built from SHA
    #[arg(
        long,
        value_name = "SHA",
        num_args = 0..=1,
        default_missing_value = update::DEV_NEWEST
    )]
    dev: Option<String>,
}

impl ChannelArgs {
    pub(super) fn channel(self) -> update::Channel {
        match (self.beta, self.dev) {
            (true, _) => update::Channel::Beta,
            (_, Some(sha)) if sha == update::DEV_NEWEST => update::Channel::Dev(None),
            (_, Some(sha)) => update::Channel::Dev(Some(sha)),
            _ => update::Channel::Stable,
        }
    }
}
