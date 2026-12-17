use clap::{CommandFactory, Parser, Subcommand};
use std::path::PathBuf;

use synth::spec::Severity;
use synth::view::format::Format;
use synth::{release, update};

/// synth | rust+luaJIT audio workstation
#[derive(Parser)]
#[command(
    version = release::VERSION,
    disable_help_flag = true,
    disable_version_flag = true
)]
pub(super) struct Args {
    #[command(subcommand)]
    pub(super) command: Commands,
    /// include debug diagnostics
    #[arg(short, long, global = true)]
    pub(super) verbose: bool,
    /// debug, info, warn, error (also: RUST_LOG, settings.lua)
    #[arg(long, global = true, value_parser = severity)]
    pub(super) log_level: Option<Severity>,
    #[command(flatten)]
    pub(super) format: FormatArgs,
    /// print version
    #[arg(short = 'V', long, action = clap::ArgAction::Version)]
    version: Option<bool>,
    /// print help
    #[arg(short, long, global = true, action = clap::ArgAction::Help)]
    help: Option<bool>,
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
    /// output JSON
    #[arg(long, global = true)]
    json: bool,
    /// output TOML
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
    /// Run and live play a scene in Terminal User Interface
    Tui { path: Option<PathBuf> },
    /// Play a scene sequence, then exit
    Play { path: PathBuf },
    /// Open and edit files to customize anything
    Edit {
        /// settings, a scene, or a path in SYNTH_HOME like instrument/morph;
        /// none opens the folder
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
    /// Diagnose environment, settings, and files
    Doctor,
    /// Lint a scene file (scripts and CI)
    Check {
        /// scene to lint: a file, or the name of one in $SYNTH_HOME/scenes/
        path: PathBuf,
        /// sample rate to bake at; envelope lengths depend on it
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
    /// Write report.jsonl, including application and OS logs
    Log(LogArgs),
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
    /// Update from GitHub
    Update {
        #[command(flatten)]
        channel: ChannelArgs,
        /// download, verify, and unpack the build, but leave this binary
        #[arg(long)]
        dry_run: bool,
    },
    /// Print version
    Version,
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
