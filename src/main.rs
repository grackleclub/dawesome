use anyhow::Context;
use clap::{CommandFactory, Parser, Subcommand};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use tracing::debug;
use tracing_subscriber::fmt::format::FmtSpan;

use synth::input::Gating;
use synth::session::Session;
use synth::view::format::{self, Format};
use synth::view::report;
use synth::{audio, install, output, release, script, terminal, update, view};

/// synth | rust+luaJIT terminal synthesizer
#[derive(Parser)]
#[command(version = release::VERSION)]
struct Args {
    #[command(subcommand)]
    command: Commands,
    #[command(flatten)]
    format: FormatArgs,
}

/// How a command prints its result on stdout; neither is the human format.
/// [`FormatArgs::format`] rejects both: clap does not check a group or a
/// conflict between a global arg given before the command and one after it.
#[derive(clap::Args)]
struct FormatArgs {
    /// print the result as JSON
    #[arg(long, global = true)]
    json: bool,
    /// print the result as TOML
    #[arg(long, global = true)]
    toml: bool,
}

impl FormatArgs {
    /// The format given, or `Pretty` for none; both exit as any other
    /// usage error does.
    fn format(&self) -> Format {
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

    fn given(&self) -> bool {
        self.json || self.toml
    }
}

#[derive(Subcommand)]
enum Commands {
    /// Diagnose the environment, config, and built-in copies
    Doctor,
    /// Lint a scene without touching the terminal, for scripts and CI
    Check {
        /// scene to lint: a file, or the name of one at the custom folder's root
        path: PathBuf,
        /// sample rate to bake at; envelope lengths depend on it
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
    /// Play a scene's sequences through the default output device; a name
    /// with no file is a scene at the custom folder's root
    Play { path: PathBuf },
    /// Play live from the keyboard; without a path, the default scene; a
    /// name with no file is a scene at the custom folder's root
    Tui { path: Option<PathBuf> },
    /// Open config.lua in $VISUAL or $EDITOR, creating it if needed, and
    /// offering to add newer options to an out-of-date one
    Config {
        /// add newer options without asking
        #[arg(long)]
        yes: bool,
    },
    /// Open your custom folder in $VISUAL or $EDITOR, creating it and
    /// copying in the built-in modules if needed, and adding a device file
    /// for each newly connected MIDI device
    Custom {
        /// print the folder's path instead, for editors that cannot open one
        #[arg(long, conflicts_with = "sync")]
        path: bool,
        /// bring the built-in copies up to date, asking about edited ones,
        /// without opening the editor; `update` runs this
        #[arg(long)]
        sync: bool,
    },
    /// Copy this binary to $XDG_BIN_HOME, or ~/.local/bin
    Install {
        /// leave PATH alone; print how to add it
        #[arg(long)]
        no_modify_path: bool,
    },
    /// Remove this binary and its PATH line
    Uninstall {
        /// also remove synth's config, data, state, and runtime folders:
        /// config.lua, .luarc.json, the custom folder, the log, and the live log.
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
    /// Follow the log in colour: live while synth runs, else from log.jsonl
    Log,
}

/// At most one channel; none means stable.
#[derive(clap::Args)]
#[group(multiple = false)]
struct ChannelArgs {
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
    fn channel(self) -> update::Channel {
        match (self.beta, self.dev) {
            (true, _) => update::Channel::Beta,
            (_, Some(sha)) if sha == update::DEV_NEWEST => update::Channel::Dev(None),
            (_, Some(sha)) => update::Channel::Dev(Some(sha)),
            _ => update::Channel::Stable,
        }
    }
}

// the one place a failed command is reported
#[allow(clippy::print_stderr)]
fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            match scene_error(&e) {
                Some(error) => eprint!("{}", view::snippet::error(error)),
                None => eprintln!("error: {e:#}"),
            }
            ExitCode::FAILURE
        }
    }
}

/// The scene error `e` is, as it was returned: context added on the way
/// out would be dropped by drawing only the scene error.
fn scene_error(e: &anyhow::Error) -> Option<&script::Error> {
    match (**e).downcast_ref::<synth::session::Error>() {
        Some(synth::session::Error::Scene(error)) => Some(error),
        _ => (**e).downcast_ref::<script::Error>(),
    }
}

// never to stdout to avoid collisions with the TUI
const FAULTS: &str = "synth::audio::fault=warn";
/// What a scene logs, every level, kept in the file only unless RUST_LOG
/// says otherwise.
const SCENE: &str = "synth::scene=debug";
/// Why a synth has no live log, which the file records whatever RUST_LOG.
const LIVE: &str = "synth::log=warn";

/// A layer's filter: RUST_LOG, else `defaults`; faults, the live log's
/// state, and CLI notices whatever it says. One per layer: an EnvFilter is
/// not Clone.
fn filter(defaults: &str) -> anyhow::Result<tracing_subscriber::EnvFilter> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(defaults));
    Ok(filter
        .add_directive(FAULTS.parse().context("fault log directive")?)
        .add_directive(LIVE.parse().context("live log directive")?)
        .add_directive(format!("{}=info", synth::log::CLI).parse()?))
}

// faults are always written by a command that `streams`; RUST_LOG adds
// whatever else it names, and is the one case where a log that cannot be
// opened stops synth. without it, other commands leave the log alone, so a
// `synth check` does not trim the log of a session still playing.
// `log` reads the file, so it never opens it for writing.
// CLI notices reach stderr from every command, the TUI's included, since
// none is raised while it draws.
fn tracing_init(command: &Commands) -> anyhow::Result<Option<synth::log::Listening>> {
    use tracing_subscriber::filter::Targets;
    use tracing_subscriber::fmt::writer::MakeWriterExt;
    use tracing_subscriber::layer::{Layer, SubscriberExt};
    use tracing_subscriber::util::SubscriberInitExt;

    let streams = matches!(command, Commands::Play { .. } | Commands::Tui { .. });
    let stderr = matches!(
        command,
        Commands::Play { .. } | Commands::Check { .. } | Commands::Doctor
    );
    let rust_log = std::env::var_os("RUST_LOG").is_some();
    let logs = !matches!(command, Commands::Log) && (rust_log || streams || stderr);
    let mut unlogged = None;
    let file = match logs {
        true => match log_file(streams) {
            Ok(file) => file,
            Err(e) if !rust_log => {
                unlogged = Some(e);
                None
            }
            Err(e) => return Err(e),
        },
        false => None,
    };
    let socket = synth::log::Socket::default();
    let live = match file.is_some() && streams {
        true => live_log(&socket),
        false => Ok(None),
    };
    let file = match file {
        Some(file) => Some(
            tracing_subscriber::fmt::layer()
                .json()
                .with_writer(file.and(socket))
                .with_span_events(FmtSpan::CLOSE)
                .with_filter(filter(&format!("{FAULTS},{SCENE}"))?),
        ),
        None => None,
    };
    let stderr = match stderr {
        true => Some(
            tracing_subscriber::fmt::layer()
                .with_writer(std::io::stderr)
                .with_ansi(std::io::stderr().is_terminal())
                .with_span_events(FmtSpan::CLOSE)
                .with_filter(
                    filter(FAULTS)?.add_directive(format!("{}=off", synth::log::CLI).parse()?),
                ),
        ),
        false => None,
    };
    let cli = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .without_time()
        .with_target(false)
        .with_filter(Targets::new().with_target(synth::log::CLI, tracing::Level::INFO));
    tracing_subscriber::registry()
        .with(file)
        .with(stderr)
        .with(cli)
        .init();
    if let Some(e) = unlogged {
        tracing::warn!(target: synth::log::CLI, error = format!("{e:#}"), "faults go unlogged");
    }
    match live {
        Ok(listening) => Ok(listening),
        Err(e) => {
            tracing::warn!(target: synth::log::CLI, error = format!("{e:#}"), "no live log");
            Ok(None)
        }
    }
}

/// `$XDG_STATE_HOME/synth/log.jsonl`, else `~/.local/state/synth/log.jsonl`,
/// or `%APPDATA%\synth\log.jsonl` on Windows, trimmed and opened to
/// append; `None` for a command that does not `stream` unless RUST_LOG
/// asks for a log.
fn log_file(streams: bool) -> anyhow::Result<Option<std::fs::File>> {
    if !streams && std::env::var_os("RUST_LOG").is_none() {
        return Ok(None);
    }
    let path = script::log_path()
        .context("no log directory: set XDG_STATE_HOME or HOME, or APPDATA on Windows")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    }
    // a config.lua that does not load leaves the log untrimmed; the command
    // reports that error itself
    let trim_kb = script::config().map_or(0, |config| config.log.trim_size_kb);
    synth::log::open(&path, trim_kb * 1024)
        .map(Some)
        .with_context(|| format!("open {}", path.display()))
}

/// Starts the live log at `$XDG_RUNTIME_DIR/synth/log.sock`, or says why
/// there is none; the file is written either way. `None` on Windows.
fn live_log(socket: &synth::log::Socket) -> anyhow::Result<Option<synth::log::Listening>> {
    #[cfg(unix)]
    {
        let Some(path) = script::socket_path() else {
            anyhow::bail!("no runtime directory: set XDG_RUNTIME_DIR, XDG_STATE_HOME, or HOME");
        };
        Ok(Some(synth::log::listen(&path, socket)?))
    }
    #[cfg(not(unix))]
    {
        let _ = socket;
        Ok(None)
    }
}

/// Prints the log as `synth log` reads it, until stdout closes: JSON as
/// the file holds it, one event a line, or TOML, one `[[event]]` table
/// each.
fn follow_log(format: Format) -> anyhow::Result<()> {
    use std::io::Write;

    let file = script::log_path()
        .context("no log directory: set XDG_STATE_HOME or HOME, or APPDATA on Windows")?;
    let socket = script::socket_path();
    // escape codes only for a terminal; crossterm also drops them for
    // NO_COLOR
    let color = std::io::stdout().is_terminal();
    let width = view::log::width();
    let mut out = std::io::stdout().lock();
    let followed = synth::log::follow(socket.as_deref(), &file, |event| match format {
        Format::Pretty => writeln!(out, "{}", view::log::line(event, color, width)),
        Format::Json => writeln!(out, "{event}"),
        Format::Toml => write!(out, "{}", view::log::toml(event)),
    });
    match followed {
        // `synth log | head` ends here
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        other => other.with_context(|| format!("follow {}", file.display())),
    }
}

fn run() -> anyhow::Result<ExitCode> {
    let args = Args::parse();
    if matches!(args.command, Commands::Tui { .. }) && args.format.given() {
        anyhow::bail!("tui draws the terminal, so it takes no --json or --toml");
    }
    let format = args.format.format();
    let _live_log = tracing_init(&args.command)?;
    match args.command {
        Commands::Doctor => {
            let environment = report::Environment::now(gating());
            for warning in environment.warnings() {
                tracing::warn!(target: synth::log::CLI, "{warning}");
            }
            // a config that does not load is reported as the error it is
            let config_path = script::config_path();
            let config = script::config()?;
            let builtins = config
                .custom_dir
                .as_deref()
                .map(|custom| report::Builtin::list(&script::builtins::states(custom)))
                .unwrap_or_default();
            let doctor = report::Doctor {
                environment,
                config: report::ConfigReport::new(config_path.as_deref(), &config),
                builtins,
            };
            format::print(&doctor, format)?;
        }
        Commands::Check { path, rate } => return lint(&path, rate, format),
        Commands::Play { path } => {
            let config = script::config()?;
            let path = script::scenes::resolve(&path, config.custom_dir.as_deref())?;
            play(&path, &config)?;
        }
        Commands::Tui { path } => {
            synth::terminal::require()?;
            let config = script::config()?;
            let path = path
                .map(|path| script::scenes::resolve(&path, config.custom_dir.as_deref()))
                .transpose()?;
            let mut session = Session::open(path.as_deref(), gating(), &config)?;
            let notice = script::config_outdated()?.then_some(report::OUTDATED);
            view::tui::run(&mut session, &config.tui, notice)?;
        }
        Commands::Config { yes } => return edit_config(yes, format),
        Commands::Custom { path, sync } => custom(path, sync, format)?,
        Commands::Install { no_modify_path } => {
            let installed = install::report(&install::install()?, !no_modify_path)?;
            format::print(&installed, format)?;
        }
        Commands::Uninstall { purge, yes } => {
            let removed = match purged(purge, yes)? {
                Some(folders) => install::uninstall(&folders)?,
                None => install::UninstallReport::default(),
            };
            format::print(&removed, format)?;
            if !removed.not_removed.is_empty() {
                return Err(install::Error::FoldersNotRemoved {
                    failed: removed.not_removed.len(),
                }
                .into());
            }
        }
        Commands::Update { channel, dry_run } => {
            let outcome = update::run(&channel.channel(), dry_run)?;
            format::print(&outcome, format)?;
            if let update::Outcome::Installed { path, .. } = &outcome {
                sync_custom(path);
            }
        }
        Commands::Version => {
            let version = report::Version {
                version: release::VERSION,
            };
            format::print(&version, format)?;
        }
        Commands::Log => follow_log(format)?,
    }
    Ok(ExitCode::SUCCESS)
}

/// The terminal reports a capability; the keyboard decides the policy.
/// Probing switches the terminal to raw mode, which stops the process when
/// it runs in a background job, as under `mise run test:local`, so only the commands
/// that need it ask.
fn gating() -> Gating {
    if terminal::reports_key_release() {
        Gating::Held
    } else {
        Gating::Fixed
    }
}

/// Opens `config.lua` in the user's editor, writing the template first if
/// there is no file, then checks what was saved. An out-of-date file is
/// rebuilt from the template first if the user agrees, or `yes` is set; a
/// file that does not load is opened as it is, and its error reported.
/// Every run installs the LuaLS definition file and points `.luarc.json`
/// at it.
fn edit_config(yes: bool, format: Format) -> anyhow::Result<ExitCode> {
    let path = script::config_path()
        .context("no config directory: set XDG_CONFIG_HOME or HOME, or APPDATA on Windows")?;
    // a file from a newer synth is left as it is, not opened or rebuilt
    let outdated = match script::config_outdated() {
        Err(error) if matches!(error.kind(), script::ErrorKind::ConfigNewer { .. }) => {
            return Err(error.into())
        }
        outdated => outdated.is_ok_and(|outdated| outdated),
    };
    let mut rebuilt = false;
    if !path.exists() {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        }
        std::fs::write(&path, script::config_template()?)
            .with_context(|| format!("write {}", path.display()))?;
    } else if outdated {
        tracing::warn!(target: synth::log::CLI, "{}", report::OUTDATED);
        if yes || ask_rebuild()? {
            let source = std::fs::read_to_string(&path)
                .with_context(|| format!("read {}", path.display()))?;
            let source = script::config_rebuild(&source, &path.display().to_string())?;
            std::fs::write(&path, source).with_context(|| format!("write {}", path.display()))?;
            rebuilt = true;
        }
    }
    let luarc = script::install_definitions()?
        .map(|folder| load_definitions(&path.with_file_name(".luarc.json"), &folder, yes))
        .transpose()?;

    open_in_editor(&path)?;

    match script::config() {
        Ok(config) => {
            let edit = report::ConfigEdit {
                rebuilt,
                luarc,
                config: report::ConfigReport::new(Some(&path), &config),
            };
            format::print(&edit, format)?;
            Ok(ExitCode::SUCCESS)
        }
        // saved as written; the next start reports the same error
        Err(error) => Err(error.into()),
    }
}

/// Whether to rebuild an out-of-date config.lua. No one at a terminal
/// to answer is no.
fn ask_rebuild() -> anyhow::Result<bool> {
    if !std::io::stdin().is_terminal() {
        tracing::warn!(
            target: synth::log::CLI,
            "not a terminal, so config.lua is left as it is; pass --yes to rebuild it"
        );
        return Ok(false);
    }
    Ok(view::prompt::confirm(
        view::prompt::REBUILD,
        false,
        &mut std::io::stdin().lock(),
        &mut std::io::stderr(),
    )?)
}

/// The folders `uninstall` removes with the binary: with `purge`, each of
/// synth's folders that exists, once the user agrees, or `yes` is set.
/// `None` removes nothing, as when no one at a terminal can answer.
fn purged(purge: bool, yes: bool) -> anyhow::Result<Option<Vec<PathBuf>>> {
    if !purge {
        return Ok(Some(Vec::new()));
    }
    let folders: Vec<PathBuf> = script::folders()
        .into_iter()
        .filter(|folder| folder.symlink_metadata().is_ok())
        .collect();
    if folders.is_empty() || yes {
        return Ok(Some(folders));
    }
    if !std::io::stdin().is_terminal() {
        tracing::warn!(
            target: synth::log::CLI,
            "not a terminal, so nothing is removed; pass --yes to remove synth's folders"
        );
        return Ok(None);
    }
    let chosen = view::prompt::uninstall(
        &folders,
        &mut std::io::stdin().lock(),
        &mut std::io::stderr(),
    )?;
    Ok(match chosen {
        view::prompt::Uninstall::Purge => Some(folders),
        view::prompt::Uninstall::Binary => Some(Vec::new()),
        view::prompt::Uninstall::Nothing => None,
    })
}

/// Writes the `.luarc.json` at `path` so the language server loads the
/// definition files in `folder`, or adds `folder` to one there if the user
/// agrees, or `yes` is set. Otherwise the user is given the line to add.
fn load_definitions(path: &Path, folder: &Path, yes: bool) -> anyhow::Result<report::Luarc> {
    let write = |source: String| {
        std::fs::write(path, source).with_context(|| format!("write {}", path.display()))
    };
    let path_buf = path.to_path_buf();
    let by_hand = || report::Luarc::ByHand {
        path: path_buf.clone(),
        line: script::library_line(folder),
    };
    Ok(match script::luarc(path, folder) {
        Ok(script::Luarc::Loads) => report::Luarc::Loads {
            path: path_buf.clone(),
        },
        Ok(script::Luarc::Missing(source)) => {
            write(source)?;
            report::Luarc::Wrote {
                path: path_buf.clone(),
            }
        }
        Ok(script::Luarc::Lacks(source)) => {
            if yes || ask_luarc(folder)? {
                write(source)?;
                report::Luarc::Added {
                    path: path_buf.clone(),
                    folder: folder.to_path_buf(),
                }
            } else {
                by_hand()
            }
        }
        // the file is the user's to fix; the rest of the command goes on
        Err(error) => {
            let error = anyhow::Error::new(error);
            tracing::warn!(
                target: synth::log::CLI,
                path = %path.display(),
                error = format!("{error:#}"),
                "cannot read .luarc.json"
            );
            by_hand()
        }
    })
}

/// Whether to add the definitions folder to `.luarc.json`. No one at a
/// terminal to answer is no.
fn ask_luarc(folder: &Path) -> anyhow::Result<bool> {
    if !std::io::stdin().is_terminal() {
        return Ok(false);
    }
    Ok(view::prompt::confirm(
        &view::prompt::luarc(folder),
        false,
        &mut std::io::stdin().lock(),
        &mut std::io::stderr(),
    )?)
}

/// Prints the custom folder, or creates it with a folder per kind and
/// opens it in the user's editor.
fn custom(print_path: bool, sync: bool, format: Format) -> anyhow::Result<()> {
    let dir = script::config()?.custom_dir.context(
        "no custom folder: set `custom_dir` in config.lua, or HOME, or APPDATA on Windows",
    )?;
    if print_path {
        return format::print(&report::CustomPath { path: dir }, format);
    }
    let starters = script::starters::write(&dir)?;
    // without a MIDI system there is no device to capture
    let devices = match synth::input::midi::devices() {
        Ok(devices) => script::devices::capture(&dir, &devices)?,
        Err(_) => Vec::new(),
    };
    let luarc = script::install_custom_definitions(&dir)?
        .map(|folder| load_definitions(&dir.join(".luarc.json"), &folder, false))
        .transpose()?;
    let mut builtins = report::BuiltinCopy::list(&script::builtins::write(&dir)?);
    // a question needs someone at a terminal to answer it; a script or CI
    // run is told which copies are behind and left to decide later
    if std::io::stdin().is_terminal() {
        resolve_behind(&dir, &mut builtins)?;
    }
    let custom = report::Custom {
        path: dir,
        starters,
        devices,
        luarc,
        builtins,
    };
    format::print(&custom, format)?;
    if sync {
        return Ok(());
    }
    open_in_editor(&custom.path)
}

/// Asks about each edited copy whose built-in changed since it was written,
/// and overwrites or keeps it as answered.
fn resolve_behind(dir: &Path, copies: &mut [report::BuiltinCopy]) -> anyhow::Result<()> {
    use report::CopyOutcome;
    use script::builtins;
    use view::prompt::Choice;

    let mut input = std::io::stdin().lock();
    let mut output = std::io::stderr();
    // escape codes only for a terminal; crossterm also drops them for
    // NO_COLOR
    let color = output.is_terminal();
    for copy in copies
        .iter_mut()
        .filter(|copy| copy.outcome == CopyOutcome::Behind)
    {
        copy.asked = true;
        let Some(stale) = builtins::behind(dir, copy.name)? else {
            continue;
        };
        let choice = view::prompt::overwrite(
            &stale.path,
            &stale.copy,
            stale.built_in,
            color,
            &mut input,
            &mut output,
        )?;
        copy.outcome = match choice {
            Choice::Overwrite => {
                builtins::overwrite(dir, &stale)?;
                CopyOutcome::Overwritten
            }
            Choice::Keep => {
                builtins::keep(dir, &stale)?;
                CopyOutcome::Kept
            }
        };
    }
    Ok(())
}

/// After an update, runs `custom --sync` from the new binary at `exe`, so built-in
/// copies follow the new built-ins and edited ones are asked about. What it
/// writes goes to stderr, since stdout holds the update's result. Only
/// for a custom folder that already has copies; a failure here is
/// reported, but the update itself has succeeded.
fn sync_custom(exe: &std::path::Path) {
    let Ok(Some(dir)) = script::config().map(|config| config.custom_dir) else {
        return;
    };
    if !script::builtins::written(&dir) {
        return;
    }
    // current_exe would name the replaced binary, which Linux reports as
    // deleted
    let ran = std::process::Command::new(exe)
        .args(["custom", "--sync"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut out) = child.stdout.take() {
                std::io::copy(&mut out, &mut std::io::stderr())?;
            }
            child.wait()
        });
    match ran {
        Ok(status) if status.success() => {}
        Ok(status) => tracing::warn!(
            target: synth::log::CLI,
            %status,
            "synth custom --sync failed; run it again"
        ),
        Err(error) => tracing::warn!(
            target: synth::log::CLI,
            %error,
            "could not run synth custom --sync"
        ),
    }
}

/// Opens `path`, a file or a folder, in the user's editor and waits for it.
fn open_in_editor(path: &std::path::Path) -> anyhow::Result<()> {
    let command = editor(std::env::var("VISUAL").ok(), std::env::var("EDITOR").ok());
    let (program, args) = command.split_first().context("empty editor command")?;
    let status = std::process::Command::new(program)
        .args(args)
        .arg(path)
        .status()
        .with_context(|| format!("run {}", command.join(" ")))?;
    anyhow::ensure!(
        status.success(),
        "{} exited with {status}",
        command.join(" ")
    );
    Ok(())
}

/// `$VISUAL`, else `$EDITOR`, else `vi`, split on whitespace so a value
/// like `code --wait` passes its flag. An empty variable counts as unset.
fn editor(visual: Option<String>, editor: Option<String>) -> Vec<String> {
    let chosen = [visual, editor]
        .into_iter()
        .flatten()
        .find(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "vi".to_string());
    chosen.split_whitespace().map(str::to_string).collect()
}

/// Bakes a scene and reports it; fails when the scene has warnings.
fn lint(path: &std::path::Path, rate: u32, format: Format) -> anyhow::Result<ExitCode> {
    let config = script::config()?;
    if script::config_outdated()? {
        tracing::warn!(target: synth::log::CLI, "{}", report::OUTDATED);
    }
    let path = &script::scenes::resolve(path, config.custom_dir.as_deref())?;
    let scene = script::load(
        path,
        rate,
        config.custom_dir.as_deref(),
        config.instruments_warn,
    )?;
    format::print(&report::Check::new(path, &scene, rate), format)?;
    let warnings = view::snippet::warnings(&scene);
    if !warnings.is_empty() {
        view::format::note(warnings.trim_end_matches('\n'));
    }
    if scene.clean() {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

fn play(path: &std::path::Path, config: &synth::spec::Config) -> anyhow::Result<()> {
    let output = output::audio::open(config.buffer_frames)?;
    let (sample_rate, channels) = (output.sample_rate, output.channels);

    let scene = script::load(
        path,
        sample_rate,
        config.custom_dir.as_deref(),
        config.instruments_warn,
    )?;
    if scene.timeline.events.is_empty() {
        anyhow::bail!(
            "{} has no notes to play: play it by hand with `synth tui {}`, \
             or give its scene a sequence in `play`",
            path.display(),
            path.display(),
        );
    }
    let notes = scene.timeline.events.len();
    let player = audio::Player::new(
        audio::Feed::Timeline(scene.timeline),
        scene.freqs,
        sample_rate as f32,
    )
    .with_filter(scene.filter);
    let seconds = player.total_samples() as f64 / sample_rate as f64;

    let stats = Arc::new(audio::Stats::default());
    let mut faults = audio::Faults::new(config.tui.faults);
    let _stream = output::audio::stream(&output, player, Arc::clone(&stats), None, &mut faults)?;

    // stdout carries only data, so these lines never mix into a pipe
    view::format::note(&format!(
        "{notes} events · {seconds:.1}s · {sample_rate} Hz · {channels} ch"
    ));
    std::thread::sleep(Duration::from_secs_f64(seconds) + Duration::from_millis(300));

    faults.drain();

    // structured fields rather than a preformatted string, so the log is
    // queryable per counter. one snapshot feeds both the log and the print,
    // because taking a second one would read gauges that just reset.
    let snap = stats.snapshot();
    debug!(
        frames = snap.frames,
        clipped = snap.clipped,
        non_finite = snap.non_finite,
        overruns = snap.overruns,
        errors = snap.errors,
        dropped = snap.dropped,
        peak = snap.peak,
        budget_us = snap.budget_us,
        callback_us_max = snap.callback_us_max,
        buffer_frames = snap.buffer_frames,
        output_us = snap.output_us,
        load = snap.load,
        "stream",
    );
    view::format::note(&report::stats(&snap));
    Ok(())
}

#[cfg(test)]
mod tests;
