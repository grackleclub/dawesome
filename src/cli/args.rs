use clap::{CommandFactory, Parser, Subcommand};
use std::path::PathBuf;

use dawesome::spec::Severity;
use dawesome::view::format::Format;
use dawesome::{release, update};

/// dawesome | rust+luaJIT audio workstation
#[derive(Parser)]
#[command(
    version = release::VERSION,
    disable_help_flag = true,
    disable_version_flag = true
)]
pub(super) struct Args {
    #[command(subcommand)]
    command: Option<Commands>,
    /// frames per callback for this run, 0 for the system's (also:
    /// DAWESOME_BUFFER, settings.lua)
    #[arg(short, long, global = true, value_name = "FRAMES")]
    pub(super) buffer: Option<u32>,
    /// show log events, debug included
    #[arg(short, long, global = true)]
    pub(super) verbose: bool,
    /// debug, info, warn, error (also: RUST_LOG, settings.lua)
    #[arg(short, long, global = true, value_parser = severity)]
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

impl Args {
    /// The command given, or `tui` for none.
    pub(super) fn subcommand(&self) -> &Commands {
        self.command.as_ref().unwrap_or(&BARE)
    }

    /// The scene the command plays or checks, as given.
    pub(super) fn scene(&self) -> Option<&std::path::Path> {
        match self.subcommand() {
            Commands::Tui { path } | Commands::Check { path, .. } => path.as_deref(),
            Commands::Play { path } => Some(path),
            _ => None,
        }
    }

    pub(super) fn into_subcommand(self) -> Commands {
        self.command.unwrap_or(Commands::Tui { path: None })
    }
}

static BARE: Commands = Commands::Tui { path: None };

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
    #[arg(short, long, global = true)]
    json: bool,
    /// output TOML
    #[arg(short, long, global = true)]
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
    /// Run and live play a scene in Terminal User Interface (also: bare
    /// dawesome)
    Tui {
        /// a scene, or a path in $DAWESOME_HOME like scene/lick (default:
        /// scene/default)
        path: Option<PathBuf>,
    },
    /// Play a scene sequence, then exit
    Play {
        /// a scene, or a path in $DAWESOME_HOME like scene/lick
        path: PathBuf,
    },
    /// Open and edit files to customize anything
    Edit {
        /// settings, a scene, or a path in $DAWESOME_HOME like instrument/morph
        /// (default: the folder)
        name: Option<PathBuf>,
        /// print the path, write and open nothing
        #[arg(short, long, conflicts_with = "sync")]
        path: bool,
        /// bring $DAWESOME_HOME up to date: add missing stock files, and
        /// rewrite an outdated settings.lua with your values (the old one
        /// kept as settings.lua.bak); opens nothing
        #[arg(short, long, conflicts_with = "name")]
        sync: bool,
        /// with --sync, say what it would change and write nothing
        #[arg(
            short = 'n',
            long,
            requires = "sync",
            conflicts_with_all = ["name", "path"]
        )]
        dry_run: bool,
        /// put stock NAME back, like wave/triangle, asking if it differs
        /// (default: every stock file; never your own)
        #[arg(
            short,
            long,
            value_name = "NAME",
            num_args = 0..=1,
            default_missing_value = "",
            conflicts_with_all = ["name", "path", "sync"]
        )]
        restore: Option<String>,
        /// replace --restore files without asking
        // clap skips `requires` when a conflicting arg is given, so --yes
        // conflicts with them too
        #[arg(short, long, requires = "restore", conflicts_with_all = ["name", "path", "sync"])]
        yes: bool,
    },
    /// Diagnose environment, settings, and files
    Doctor,
    /// Lint scenes and presets (scripts and CI)
    Check {
        /// a scene, a folder, or a path in $DAWESOME_HOME like scene/lick (default: all of $DAWESOME_HOME)
        path: Option<PathBuf>,
        /// bake sample rate, sets envelope lengths
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        /// print the scene report (--json and --toml always do)
        #[arg(long)]
        report: bool,
        /// fail on warnings too (CI)
        #[arg(short, long)]
        strict: bool,
    },
    /// Write report.jsonl, including application and OS logs
    Log(LogArgs),
    /// Copy this binary to $XDG_BIN_HOME, or ~/.local/bin
    Install {
        /// leave PATH alone, print how to add it
        #[arg(long)]
        no_modify_path: bool,
    },
    /// Remove this binary and its PATH line
    Uninstall {
        /// also remove config, data, state, $DAWESOME_HOME, and the log
        /// (asks first; on no, offers the binary alone)
        #[arg(short, long)]
        purge: bool,
        /// purge without asking
        #[arg(short, long, requires = "purge")]
        yes: bool,
    },
    /// Update from GitHub
    Update {
        #[command(flatten)]
        channel: ChannelArgs,
        /// download, verify, and unpack, keep this binary; settings are not
        /// synced
        #[arg(short = 'n', long)]
        dry_run: bool,
    },
    /// Print version
    Version,
}

/// What `dawesome log` reads, and where it writes.
#[derive(clap::Args)]
pub(super) struct LogArgs {
    /// stream new events (with --since: history first)
    #[arg(short, long)]
    pub(super) follow: bool,
    /// start: 3h, 1h30m, 2d, or RFC 3339
    /// (default: all, --follow: now)
    #[arg(short, long, value_name = "TIME", value_parser = time)]
    pub(super) since: Option<i64>,
    /// end: 10m or RFC 3339
    /// (default: all, --follow: none)
    #[arg(short, long, value_name = "TIME", value_parser = time)]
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
    /// output file, - for stdout (default: report.jsonl beside the log)
    #[arg(short, long, value_name = "PATH")]
    pub(super) out: Option<PathBuf>,
    /// open the report's folder in the file manager (not with --out -)
    #[arg(long)]
    pub(super) show: bool,
}

fn time(text: &str) -> Result<i64, String> {
    let now = jiff::Timestamp::now().as_microsecond();
    dawesome::log::read::bound(text, now).ok_or_else(|| {
        "expected a duration ago, as 3h, or RFC 3339, as 2026-12-15T10:00:00Z".into()
    })
}

/// At most one channel; none means stable.
#[derive(clap::Args)]
#[group(multiple = false)]
pub(super) struct ChannelArgs {
    /// highest stable release (default)
    #[arg(short, long)]
    stable: bool,
    /// highest stable or beta release
    #[arg(long)]
    beta: bool,
    /// highest build from main, or the alpha of a commit SHA or BRANCH
    #[arg(
        short,
        long,
        value_name = "SHA|BRANCH",
        num_args = 0..=1,
        default_missing_value = update::ALPHA_HIGHEST
    )]
    alpha: Option<String>,
}

impl ChannelArgs {
    pub(super) fn channel(self) -> update::Channel {
        match (self.beta, self.alpha) {
            (true, _) => update::Channel::Beta,
            (_, Some(of)) if of == update::ALPHA_HIGHEST => update::Channel::Alpha(None),
            (_, Some(of)) => update::Channel::Alpha(Some(of)),
            _ => update::Channel::Stable,
        }
    }
}
