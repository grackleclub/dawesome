use anyhow::Context;
use clap::{CommandFactory, Parser, Subcommand};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use tracing::info;

use synth::input::Gating;
use synth::session::Session;
use synth::spec::Severity;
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
    /// also show debug: in reports and on stderr
    #[arg(short, long, global = true)]
    verbose: bool,
    /// the least severe event the log records: debug, info, warn, or error;
    /// over RUST_LOG, which is over settings.lua's log.level
    #[arg(long, global = true, value_parser = severity)]
    log_level: Option<Severity>,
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
}

#[derive(Subcommand)]
enum Commands {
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
struct LogArgs {
    /// keep reading as the logs grow
    #[arg(short, long)]
    follow: bool,
    /// start here, as 2026-12-15T10:00:00Z; default: the log's first event
    #[arg(long, value_name = "TIME", value_parser = time)]
    since: Option<i64>,
    /// end here; default: the log's last event, or none with --follow
    #[arg(long, value_name = "TIME", value_parser = time)]
    until: Option<i64>,
    /// leave out PipeWire and pipewire-pulse (Linux)
    #[arg(long)]
    no_pipewire: bool,
    /// leave out WirePlumber (Linux)
    #[arg(long)]
    no_wireplumber: bool,
    /// leave out the kernel's sound lines (Linux)
    #[arg(long)]
    no_kernel: bool,
    /// leave out CoreAudio (macOS)
    #[arg(long)]
    no_coreaudio: bool,
    /// write here instead of report.jsonl beside the log; - is stdout
    #[arg(long, value_name = "PATH")]
    out: Option<PathBuf>,
}

fn time(text: &str) -> Result<i64, String> {
    synth::log::read::parse_time(text)
        .ok_or_else(|| "expected RFC 3339 with an offset, as 2026-12-15T10:00:00Z".to_string())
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

// single point of reporting for a failed command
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

// The log records every source at one level; what reaches stderr is
// shown, info and above, or debug with -v. `log` reads the file, so it
// never opens it for writing; the TUI draws over stderr, so it shows the
// same on its log pane, through the queue returned, and on stderr only CLI
// notices, none of which is raised while it draws.
fn tracing_init(args: &Args) -> Option<synth::log::queue::Queue> {
    use tracing_subscriber::filter::{filter_fn, FilterExt};
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::{EnvFilter, Layer};

    let command = &args.command;
    fn cli<S>() -> impl Layer<S>
    where
        S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
    {
        tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_ansi(std::io::stderr().is_terminal())
            .without_time()
            .with_target(false)
            .with_filter(filter_fn(|meta| {
                meta.name() == synth::log::CLI && *meta.level() <= tracing::Level::INFO
            }))
    }
    if matches!(command, Commands::Log(_)) {
        tracing_subscriber::registry().with(cli()).init();
        return None;
    }
    let tui = matches!(command, Commands::Tui { .. });
    let config = script::config().ok();
    let queue = config.as_ref().map(|config| config.tui.log_queue);
    let config = config.map(|config| config.log);
    let recorded = match (
        args.log_level,
        EnvFilter::try_from_env(synth::env::RUST_LOG),
    ) {
        (Some(level), _) => EnvFilter::new(level.name()),
        (None, Ok(env)) => env,
        // a settings.lua that does not load records everything; the command
        // reports that error itself
        (None, Err(_)) => EnvFilter::new(config.map_or(Severity::Debug, |c| c.level).name()),
    };
    let shown = match args.verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    // `check` and the TUI show a scene's logging as its diagnostics; CLI
    // notices have a separate layer
    let shown = match command {
        Commands::Check { .. } | Commands::Tui { .. } => {
            format!("{},script=off", shown.name())
        }
        _ => shown.name().to_string(),
    };
    let unnamed = || filter_fn(|meta| meta.name() != synth::log::CLI);
    let (file, unlogged) = match log_file(config) {
        Ok(file) => (Some(file), None),
        Err(e) => (None, Some(e)),
    };
    let file = file.map(|file| synth::log::layer(file).with_filter(recorded));
    // a settings.lua that does not load stops the TUI before it draws
    let (pane, queue) = match queue.filter(|_| tui) {
        Some(capacity) => {
            let (layer, queue) = synth::log::queue::queue(capacity);
            let filter = EnvFilter::new(&shown).and(unnamed());
            (Some(layer.with_filter(filter)), Some(queue))
        }
        None => (None, None),
    };
    let stderr = (!tui).then(|| {
        tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_ansi(std::io::stderr().is_terminal())
            .with_filter(EnvFilter::new(&shown).and(unnamed()))
    });
    tracing_subscriber::registry()
        .with(file)
        .with(stderr)
        .with(pane)
        .with(cli())
        .init();
    if let Some(e) = unlogged {
        tracing::warn!(
            name: synth::log::CLI,
            target: "log",
            error = format!("{e:#}"),
            "nothing is logged"
        );
    }
    queue
}

/// `$XDG_STATE_HOME/synth/log.jsonl`, else `~/.local/state/synth/log.jsonl`,
/// or `%APPDATA%\synth\log.jsonl` on Windows, rotated and pruned as
/// `config` keeps it, and opened to append.
fn log_file(config: Option<synth::spec::LogConfig>) -> anyhow::Result<std::fs::File> {
    let path = script::log_path()
        .context("no log directory: set XDG_STATE_HOME or HOME, or APPDATA on Windows")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    }
    // a settings.lua that does not load leaves the log as it is
    let keep = match config {
        Some(config) => synth::log::Keep {
            size: config.size_kb * 1024,
            age: Duration::from_secs(config.age_hours * 3600),
            strict: config.strict,
        },
        None => synth::log::Keep {
            size: u64::MAX,
            age: Duration::MAX,
            strict: false,
        },
    };
    synth::log::open(&path, &keep).with_context(|| format!("open {}", path.display()))
}

/// Writes the log as `synth log` reads it: to `report.jsonl` beside the
/// log, printing its path, or to `args.out`, where `-` is stdout; with
/// `--follow` and no `--out`, to stdout as each entry comes. JSON is one
/// entry a line, TOML one `[[event]]` table each, and a terminal gets
/// [`view::log::line`]s.
fn read_log(args: &LogArgs, format: Format) -> anyhow::Result<()> {
    use std::io::Write;

    let file = script::log_path()
        .context("no log directory: set XDG_STATE_HOME or HOME, or APPDATA on Windows")?;
    let options = synth::log::read::Options {
        follow: args.follow,
        since: args.since,
        until: args.until,
        skip: synth::log::read::Skip {
            pipewire: args.no_pipewire,
            wireplumber: args.no_wireplumber,
            kernel: args.no_kernel,
            coreaudio: args.no_coreaudio,
        },
    };
    let target =
        match &args.out {
            Some(path) if path.as_os_str() == "-" => None,
            Some(path) => Some(path.clone()),
            None if args.follow => None,
            None => Some(script::report_path().context(
                "no report directory: set XDG_STATE_HOME or HOME, or APPDATA on Windows",
            )?),
        };
    let mut out: Box<dyn Write> = match &target {
        Some(path) => {
            if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("create {}", dir.display()))?;
            }
            let made = std::fs::File::create(path)
                .with_context(|| format!("create {}", path.display()))?;
            Box::new(std::io::BufWriter::new(made))
        }
        None => Box::new(std::io::stdout().lock()),
    };
    let zone = jiff::tz::TimeZone::system();
    let shown = pretty(format, target.is_none(), std::io::stdout().is_terminal());
    // the history is all read before it is shown, so its column fits the
    // names it has; following fits every outside source, and widens for a
    // longer target as one comes
    let mut history = Vec::new();
    let mut width = synth::log::read::names(options.skip)
        .iter()
        .map(|name| name.chars().count())
        .max()
        .unwrap_or(0);
    let read = synth::log::read::read(&file, &options, |entry| {
        match (format, shown) {
            (Format::Toml, _) => write!(out, "{}", view::log::toml(entry))?,
            (_, true) if !args.follow => {
                history.push(entry.clone());
                return Ok(());
            }
            (_, true) => {
                width = width.max(entry.name().chars().count());
                writeln!(out, "{}", view::log::line(entry, width, &zone))?
            }
            // --json is the default, so it changes nothing
            (_, false) => writeln!(out, "{}", serde_json::to_string(entry)?)?,
        }
        match args.follow {
            true => out.flush(),
            false => Ok(()),
        }
    })
    .and_then(|()| {
        let width = history
            .iter()
            .map(|e| e.name().chars().count())
            .max()
            .unwrap_or(0);
        history
            .iter()
            .try_for_each(|entry| writeln!(out, "{}", view::log::line(entry, width, &zone)))
    })
    .and_then(|()| out.flush());
    match read {
        // `synth log | head` ends here
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => return Ok(()),
        other => other.with_context(|| format!("read {}", file.display()))?,
    }
    if let Some(path) = target {
        format::print_text(&format!("{}\n", path.display()))?;
    }
    Ok(())
}

/// Whether `synth log` draws lines: for a terminal on stdout, unless
/// TOML is asked for.
fn pretty(format: Format, stdout: bool, terminal: bool) -> bool {
    format != Format::Toml && stdout && terminal
}

fn run() -> anyhow::Result<ExitCode> {
    let args = Args::parse();
    let format = args.format.format();
    let queue = tracing_init(&args);
    match args.command {
        Commands::Doctor => {
            let environment = report::Environment::now(gating());
            for warning in environment.warnings() {
                tracing::warn!(name: synth::log::CLI, target: "doctor", "{warning}");
            }
            // a config that does not load is reported as the error it is
            let config_path = script::settings_path()?;
            let config = script::config()?;
            // a folder synth has written to gets a current index; none is made
            if let Some(home) = config.custom.as_deref().filter(|home| home.is_dir()) {
                script::home::refresh(home)?;
            }
            let doctor = report::Doctor {
                environment,
                midi: report::Midi::now(),
                config: report::ConfigReport::new(config_path.as_deref(), &config),
                missing: config
                    .custom
                    .as_deref()
                    .map(script::home::missing)
                    .unwrap_or_default()
                    .into_iter()
                    .map(report::MissingStock::new)
                    .collect(),
            };
            format::print(&doctor, format)?;
        }
        Commands::Check { path, rate } => return lint(&path, rate, args.verbose, format),
        Commands::Play { path } => {
            let config = script::config()?;
            ready(config.custom.as_deref())?;
            let path = script::scenes::resolve(&path, config.custom.as_deref())?;
            play(&path, &config)?;
        }
        Commands::Tui { path } => {
            synth::terminal::require()?;
            let config = script::config()?;
            ready(config.custom.as_deref())?;
            let path = path
                .map(|path| script::scenes::resolve(&path, config.custom.as_deref()))
                .transpose()?;
            let mut session = Session::open(path.as_deref(), gating(), &config)?;
            let _watch = config
                .custom
                .clone()
                .map(|home| script::home::Watch::start(home, config.index_poll));
            let notice = script::config_outdated()?.then_some(report::OUTDATED);
            let least = match args.verbose {
                true => Severity::Debug,
                false => Severity::Info,
            };
            view::tui::run(&mut session, &config.tui, notice, queue, least)?;
        }
        Commands::Edit {
            restore: Some(name),
            yes,
            ..
        } => restore(&name, yes, format)?,
        Commands::Edit {
            name,
            path,
            sync,
            yes,
            restore: None,
        } => edit(name.as_deref(), path, sync, yes, format)?,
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
        Commands::Log(log) => read_log(&log, format)?,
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

/// Whether to rebuild an out-of-date settings.lua. No one at a terminal
/// to answer is no.
fn ask_rebuild() -> anyhow::Result<bool> {
    if !std::io::stdin().is_terminal() {
        tracing::warn!(
            name: synth::log::CLI,
            target: "edit",
            "not a terminal, so settings.lua is left as it is; pass --yes to rebuild it"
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
            name: synth::log::CLI,
            target: "install",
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
            if yes || ask_luarc()? {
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
                name: synth::log::CLI,
                target: "edit",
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
fn ask_luarc() -> anyhow::Result<bool> {
    if !std::io::stdin().is_terminal() {
        return Ok(false);
    }
    Ok(view::prompt::confirm(
        view::prompt::LUARC,
        false,
        &mut std::io::stdin().lock(),
        &mut std::io::stderr(),
    )?)
}

/// Readies the home folder, when there is one: the stock files when synth
/// creates it, and `.meta.lua` for this build. Returns the stock files written, each
/// logged.
fn ready(home: Option<&Path>) -> anyhow::Result<Vec<String>> {
    let Some(home) = home else {
        return Ok(Vec::new());
    };
    let wrote = script::home::ready(home)?;
    for file in &wrote {
        info!(target: "home", file, "stock file written");
    }
    Ok(wrote)
}

/// `synth edit`: prints SYNTH_HOME, or the file `name` names, or readies
/// the folder and opens one of them in the user's editor. The folder gets
/// the stock files when synth creates it, settings.lua, and a `.luarc.json`
/// that loads `.meta.lua`. `settings` is rebuilt first when out of date, if
/// the user agrees or `yes` is set, and its settings reported once saved.
fn edit(
    name: Option<&Path>,
    print_path: bool,
    sync: bool,
    yes: bool,
    format: Format,
) -> anyhow::Result<()> {
    let dir = script::custom_folder()?
        .context("no SYNTH_HOME: set it, XDG_DATA_HOME, or HOME, or APPDATA on Windows")?;
    let settings = dir.join(script::SETTINGS);
    let opens_settings =
        name.is_some_and(|name| name.with_extension("lua") == Path::new(script::SETTINGS));
    let target = |dir: &Path| -> anyhow::Result<PathBuf> {
        Ok(match name {
            None => dir.to_path_buf(),
            Some(_) if opens_settings => settings.clone(),
            Some(name) => script::scenes::resolve(name, Some(dir))?,
        })
    };
    if print_path {
        return format::print(
            &report::EditPath {
                path: target(&dir)?,
            },
            format,
        );
    }
    // a file from a newer synth is left as it is, not opened or rebuilt
    let outdated = match script::config_outdated() {
        Err(error) if matches!(error.kind(), script::ErrorKind::ConfigNewer { .. }) => {
            return Err(error.into())
        }
        outdated => outdated.is_ok_and(|outdated| outdated),
    };
    let mut files: Vec<_> = script::home::ready(&dir)?
        .into_iter()
        .map(report::FileChange::added)
        .collect();
    let target = target(&dir)?;
    if !settings.exists() {
        std::fs::write(&settings, script::config_template()?)
            .with_context(|| format!("write {}", settings.display()))?;
        files.push(report::FileChange::added(script::SETTINGS.to_string()));
    } else if outdated && opens_settings {
        tracing::warn!(name: synth::log::CLI, target: "edit", "{}", report::OUTDATED);
        if yes || ask_rebuild()? {
            let source = std::fs::read_to_string(&settings)
                .with_context(|| format!("read {}", settings.display()))?;
            let source = script::config_rebuild(&source, &settings.display().to_string())?;
            std::fs::write(&settings, source)
                .with_context(|| format!("write {}", settings.display()))?;
            files.push(report::FileChange::updated(script::SETTINGS.to_string()));
        }
    }
    let mut custom = report::Custom {
        location: install::tilde(&dir),
        path: dir,
        files,
        luarc: None,
        settings: None,
    };
    // the list comes first, so the question after it reads on its own
    if format == Format::Pretty {
        format::print(&custom, format)?;
    }
    let meta = Path::new(script::home::META);
    custom.luarc = Some(load_definitions(
        &custom.path.join(".luarc.json"),
        meta,
        false,
    )?);
    if let (Format::Pretty, Some(luarc)) = (format, &custom.luarc) {
        format::print_text(&luarc.file_line())?;
    }
    if !sync {
        // a settings.lua that does not load opens all the same, unwatched
        let _watch = script::config()
            .ok()
            .map(|config| script::home::Watch::start(custom.path.clone(), config.index_poll));
        open_in_editor(&target, &custom.path)?;
    }
    if opens_settings {
        // saved as written; the next start reports the same error
        let config = script::config()?;
        custom.settings = Some(report::ConfigReport::new(Some(&settings), &config));
    }
    match (format, &custom.settings) {
        (Format::Pretty, Some(settings)) => format::print(settings, format),
        (Format::Pretty, None) => Ok(()),
        _ => format::print(&custom, format),
    }
}

/// `synth edit --restore`: writes back the stock version of the file `name`
/// names, asking before replacing one that differs, or every missing
/// stock file when `name` is empty.
fn restore(name: &str, yes: bool, format: Format) -> anyhow::Result<()> {
    use script::home::{self, Restored};

    let dir = script::custom_folder()?
        .context("no SYNTH_HOME: set it, XDG_DATA_HOME, or HOME, or APPDATA on Windows")?;
    let paths: Vec<&'static str> = match name {
        "" => home::STOCK
            .iter()
            .map(|(path, _)| *path)
            .filter(|path| dir.join(path).symlink_metadata().is_err())
            .collect(),
        name => vec![home::stock_path(name).with_context(|| format!("no stock file {name}"))?],
    };
    let mut files = Vec::new();
    for path in paths {
        let replace = || -> bool {
            if yes {
                return true;
            }
            if !std::io::stdin().is_terminal() {
                tracing::warn!(
                    name: synth::log::CLI,
                    target: "edit",
                    path,
                    "not a terminal, so the file is kept; pass --yes to replace it"
                );
                return false;
            }
            view::prompt::confirm(
                &view::prompt::restore(path),
                false,
                &mut std::io::stdin().lock(),
                &mut std::io::stderr(),
            )
            .unwrap_or(false)
        };
        let change = match home::restore(&dir, path, replace)? {
            Some(Restored::Written) => report::FileChange::added(path.to_string()),
            Some(Restored::Replaced) => report::FileChange::updated(path.to_string()),
            Some(Restored::Kept) => report::FileChange::kept(path.to_string()),
            None => continue,
        };
        files.push(change);
    }
    let restored = report::Custom {
        location: install::tilde(&dir),
        path: dir,
        files,
        luarc: None,
        settings: None,
    };
    format::print(&restored, format)
}

/// After an update, runs `edit --sync` from the new binary at `exe`, so
/// `.meta.lua` has the new build's types. What it writes goes to stderr,
/// since stdout holds the update's result. Only for a home folder that
/// exists; a failure here is reported, but the update itself has
/// succeeded.
fn sync_custom(exe: &std::path::Path) {
    let Ok(Some(dir)) = script::custom_folder() else {
        return;
    };
    if !dir.is_dir() {
        return;
    }
    // current_exe would name the replaced binary, which Linux reports as
    // deleted
    let ran = std::process::Command::new(exe)
        .args(["edit", "--sync"])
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
            name: synth::log::CLI,
            target: "update",
            %status,
            "synth edit --sync failed; run it again"
        ),
        Err(error) => tracing::warn!(
            name: synth::log::CLI,
            target: "update",
            %error,
            "could not run synth edit --sync"
        ),
    }
}

/// Opens `path`, a file or a folder, in the user's editor and waits for
/// it, first saying which editor and why. The editor runs in `dir`, so its
/// relative paths, file finders, and shell commands start there.
fn open_in_editor(path: &Path, dir: &Path) -> anyhow::Result<()> {
    let var = |name: &str| std::env::var(name).ok();
    // a settings.lua that does not load still opens, in the next editor
    let setting = script::config()
        .map(|config| config.editor)
        .unwrap_or_default();
    let (command, source) = editor(
        var(synth::env::VISUAL),
        var(synth::env::EDITOR),
        setting,
        var(synth::env::TERM_PROGRAM),
        cfg!(windows),
    );
    let (program, args) = command.split_first().context("empty editor command")?;
    let shown = command.join(" ");
    tracing::info!(
        name: synth::log::CLI,
        target: "edit",
        editor = shown,
        reason = source.reason(),
        "opening"
    );
    let status = std::process::Command::new(program)
        .args(args)
        .arg(path)
        .current_dir(dir)
        .status()
        .with_context(|| format!("run {shown}"))?;
    anyhow::ensure!(status.success(), "{shown} exited with {status}");
    Ok(())
}

/// Where the editor command came from.
#[derive(Debug, PartialEq)]
enum EditorSource {
    Visual,
    Editor,
    Setting,
    VsCode,
    Fallback,
}

impl EditorSource {
    fn reason(&self) -> &'static str {
        match self {
            Self::Visual => synth::env::VISUAL,
            Self::Editor => synth::env::EDITOR,
            Self::Setting => "editor in settings.lua",
            Self::VsCode => "TERM_PROGRAM=vscode",
            Self::Fallback => "VISUAL and EDITOR unset",
        }
    }
}

/// `$VISUAL`, else `$EDITOR`, else settings.lua's `editor`, else
/// `code --wait` in VS Code's terminal, which sets neither variable, else
/// `notepad` on Windows, which has no `vi`, else `vi`. Each is split on
/// whitespace so a value like `code --wait` passes its flag. An empty
/// value counts as unset.
fn editor(
    visual: Option<String>,
    editor: Option<String>,
    setting: Vec<String>,
    term_program: Option<String>,
    windows: bool,
) -> (Vec<String>, EditorSource) {
    let split =
        |value: &str| -> Vec<String> { value.split_whitespace().map(str::to_string).collect() };
    let from_env = [
        (visual, EditorSource::Visual),
        (editor, EditorSource::Editor),
    ]
    .into_iter()
    .filter_map(|(value, source)| Some((split(&value?), source)))
    .find(|(command, _)| !command.is_empty());
    if let Some(found) = from_env {
        return found;
    }
    if !setting.is_empty() {
        return (setting, EditorSource::Setting);
    }
    if term_program.as_deref() == Some("vscode") {
        return (split("code --wait"), EditorSource::VsCode);
    }
    let fallback = if windows { "notepad" } else { "vi" };
    (split(fallback), EditorSource::Fallback)
}

/// Bakes a scene and reports it; fails when the scene has warnings.
fn lint(
    path: &std::path::Path,
    rate: u32,
    verbose: bool,
    format: Format,
) -> anyhow::Result<ExitCode> {
    let config = script::config()?;
    ready(config.custom.as_deref())?;
    if script::config_outdated()? {
        tracing::warn!(name: synth::log::CLI, target: "check", "{}", report::OUTDATED);
    }
    let path = &script::scenes::resolve(path, config.custom.as_deref())?;
    let scene = script::load(
        path,
        rate,
        config.custom.as_deref(),
        config.instruments_warn,
    )?;
    let least = match verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    format::print(&report::Check::new(path, &scene, rate, least), format)?;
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
    let output = output::audio::open(config.buffer.size)?;
    let sample_rate = output.sample_rate;

    let scene = script::load(
        path,
        sample_rate,
        config.custom.as_deref(),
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
    let _stream = output::audio::stream(
        &output,
        player,
        Arc::clone(&stats),
        None,
        &mut faults,
        None,
        config.watchdog,
        config.buffer.clone(),
    )?;

    // the device event already gave the rate and channels
    info!(
        target: "play",
        events = notes,
        length_ms = seconds * 1000.0,
        "playing"
    );
    std::thread::sleep(Duration::from_secs_f64(seconds) + Duration::from_millis(300));

    faults.drain();

    // structured fields rather than a preformatted string, so the log is
    // queryable per counter; stderr shows the same event
    let snap = stats.snapshot();
    info!(
        target: "output.audio",
        device = output.name,
        frames = snap.frames,
        clipped = snap.clipped,
        non_finite = snap.non_finite,
        overruns = snap.overruns,
        input_overruns = snap.input_overruns,
        errors = snap.errors,
        stalls = snap.stalls,
        dropped = snap.dropped,
        peak = snap.peak,
        budget_ms = f64::from(snap.budget_us) / 1000.0,
        callback_max_ms = f64::from(snap.callback_us_max) / 1000.0,
        buffer = snap.buffer_frames,
        output_ms = f64::from(snap.output_us) / 1000.0,
        load = snap.load,
        "played",
    );
    Ok(())
}

#[cfg(test)]
mod tests;
