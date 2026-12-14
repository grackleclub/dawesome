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
use synth::{audio, install, output, release, script, terminal, update, view};

/// synth | rust+luaJIT terminal synthesizer
#[derive(Parser)]
#[command(version = release::VERSION)]
struct Args {
    #[command(subcommand)]
    command: Commands,
    /// also show debug: in reports and on stderr
    #[arg(short, long, global = true)]
    verbose: bool,
    /// the least severe event the log records: debug, info, warn, or error;
    /// over RUST_LOG, which is over config.lua's log.level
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
        .find(|severity| severity.label() == text)
        .ok_or_else(|| "expected debug, info, warn, or error".to_string())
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
    /// Follow the log in colour: live while synth runs, else from log.jsonl and the files it rotated to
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
// same on its log pane, through the queue returned.
fn tracing_init(
    args: &Args,
) -> anyhow::Result<(
    Option<synth::log::Listening>,
    Option<synth::log::queue::Queue>,
)> {
    use tracing_subscriber::fmt::writer::MakeWriterExt;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::{EnvFilter, Layer};

    let command = &args.command;
    if matches!(command, Commands::Log) {
        return Ok((None, None));
    }
    let tui = matches!(command, Commands::Tui { .. });
    let streams = matches!(command, Commands::Play { .. }) || tui;
    let config = script::config().ok();
    let queue = config.as_ref().map(|config| config.tui.log_queue);
    let config = config.map(|config| config.log);
    let recorded = match (args.log_level, EnvFilter::try_from_default_env()) {
        (Some(level), _) => EnvFilter::new(level.label()),
        (None, Ok(env)) => env,
        // a config.lua that does not load records everything; the command
        // reports that error itself
        (None, Err(_)) => EnvFilter::new(config.map_or(Severity::Debug, |c| c.level).label()),
    };
    let shown = match args.verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    // `check` and the TUI show a scene's own logging as its diagnostics
    let shown = match command {
        Commands::Check { .. } | Commands::Tui { .. } => {
            format!("{},synth::scene=off", shown.label())
        }
        _ => shown.label().to_string(),
    };
    let file = match log_file(config) {
        Ok(file) => Some(file),
        Err(e) => {
            eprintln!("warning: nothing is logged: {e:#}");
            None
        }
    };
    let socket = synth::log::Socket::default();
    let live = match file.is_some() && streams {
        true => live_log(&socket),
        false => Ok(None),
    };
    let file = file.map(|file| synth::log::layer(file.and(socket)).with_filter(recorded));
    // a config.lua that does not load stops the TUI before it draws
    let (pane, queue) = match queue.filter(|_| tui) {
        Some(capacity) => {
            let (layer, queue) = synth::log::queue::queue(capacity);
            (Some(layer.with_filter(EnvFilter::new(&shown))), Some(queue))
        }
        None => (None, None),
    };
    let stderr = (!tui).then(|| {
        tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_ansi(std::io::stderr().is_terminal())
            .with_filter(EnvFilter::new(shown))
    });
    tracing_subscriber::registry()
        .with(file)
        .with(stderr)
        .with(pane)
        .init();
    match live {
        Ok(listening) => Ok((listening, queue)),
        Err(e) => {
            // the TUI shows nothing of stderr's layer
            if tui {
                eprintln!("warning: no live log: {e:#}");
            }
            tracing::warn!(target: "synth::log", "no live log: {e:#}");
            Ok((None, queue))
        }
    }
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
    // a config.lua that does not load leaves the log as it is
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

/// Prints the log as `synth log` reads it, until stdout closes.
fn follow_log() -> anyhow::Result<()> {
    use std::io::Write;

    let file = script::log_path()
        .context("no log directory: set XDG_STATE_HOME or HOME, or APPDATA on Windows")?;
    let socket = script::socket_path();
    // escape codes only for a terminal; crossterm also drops them for
    // NO_COLOR
    let color = std::io::stdout().is_terminal();
    let width = view::log::width();
    let mut out = std::io::stdout().lock();
    let followed = synth::log::follow(socket.as_deref(), &file, |event| {
        writeln!(out, "{}", view::log::line(event, color, width))
    });
    match followed {
        // `synth log | head` ends here
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        other => other.with_context(|| format!("follow {}", file.display())),
    }
}

fn run() -> anyhow::Result<ExitCode> {
    let args = Args::parse();
    let (_live_log, queue) = tracing_init(&args)?;
    match args.command {
        Commands::Doctor => {
            view::report::environment(gating());
            println!();
            // a config that does not load is reported as the error it is
            let config_path = script::config_path();
            let config = script::config()?;
            view::report::config(config_path.as_deref(), &config);
            if let Some(custom) = &config.custom_dir {
                println!();
                view::report::builtins(&script::builtins::states(custom));
            }
        }
        Commands::Check { path, rate } => return lint(&path, rate, args.verbose),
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
            let notice = script::config_outdated()?.then_some(view::report::OUTDATED);
            let least = match args.verbose {
                true => Severity::Debug,
                false => Severity::Info,
            };
            view::tui::run(&mut session, &config.tui, notice, queue, least)?;
        }
        Commands::Config { yes } => return edit_config(yes),
        Commands::Custom { path, sync } => custom(path, sync)?,
        Commands::Install { no_modify_path } => {
            install::report(&install::install()?, !no_modify_path)?;
        }
        Commands::Uninstall { purge, yes } => match purged(purge, yes)? {
            Some(folders) => install::uninstall(&folders)?,
            None => println!("nothing removed"),
        },
        Commands::Update { channel, dry_run } => match update::run(&channel.channel(), dry_run)? {
            update::Outcome::Current(version) => println!("synth {version} is current"),
            update::Outcome::Installed { from, to, path } => {
                println!("synth {from} -> {to}");
                sync_custom(&path);
            }
            update::Outcome::Checked { to, path } => {
                println!("synth {to} verified; would replace {}", path.display());
            }
        },
        Commands::Version => print!("{}", Args::command().render_version()),
        Commands::Log => follow_log()?,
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
fn edit_config(yes: bool) -> anyhow::Result<ExitCode> {
    let path = script::config_path()
        .context("no config directory: set XDG_CONFIG_HOME or HOME, or APPDATA on Windows")?;
    // a file from a newer synth is left as it is, not opened or rebuilt
    let outdated = match script::config_outdated() {
        Err(error) if matches!(error.kind(), script::ErrorKind::ConfigNewer { .. }) => {
            return Err(error.into())
        }
        outdated => outdated.is_ok_and(|outdated| outdated),
    };
    if !path.exists() {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        }
        std::fs::write(&path, script::config_template()?)
            .with_context(|| format!("write {}", path.display()))?;
    } else if outdated {
        println!("{}", view::report::OUTDATED);
        if yes || ask_rebuild()? {
            let source = std::fs::read_to_string(&path)
                .with_context(|| format!("read {}", path.display()))?;
            let rebuilt = script::config_rebuild(&source, &path.display().to_string())?;
            std::fs::write(&path, rebuilt).with_context(|| format!("write {}", path.display()))?;
            println!("added newer options to {}", path.display());
        }
    }
    if let Some(folder) = script::install_definitions()? {
        load_definitions(&path.with_file_name(".luarc.json"), &folder, yes)?;
    }

    open_in_editor(&path)?;

    match script::config() {
        Ok(config) => {
            view::report::config(Some(&path), &config);
            Ok(ExitCode::SUCCESS)
        }
        // saved as written; the next start reports the same error
        Err(error) => {
            eprintln!("error: {error:#}");
            Ok(ExitCode::FAILURE)
        }
    }
}

/// Whether to rebuild an out-of-date config.lua. No one at a terminal
/// to answer is no.
fn ask_rebuild() -> anyhow::Result<bool> {
    if !std::io::stdin().is_terminal() {
        println!("not a terminal, so config.lua is left as it is; pass --yes to rebuild it");
        return Ok(false);
    }
    Ok(view::prompt::confirm(
        view::prompt::REBUILD,
        false,
        &mut std::io::stdin().lock(),
        &mut std::io::stdout(),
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
        println!("not a terminal, so nothing is removed; pass --yes to remove synth's folders");
        return Ok(None);
    }
    let chosen = view::prompt::uninstall(
        &folders,
        &mut std::io::stdin().lock(),
        &mut std::io::stdout(),
    )?;
    Ok(match chosen {
        view::prompt::Uninstall::Purge => Some(folders),
        view::prompt::Uninstall::Binary => Some(Vec::new()),
        view::prompt::Uninstall::Nothing => None,
    })
}

/// Writes the `.luarc.json` at `path` so the language server loads the
/// definition files in `folder`, or adds `folder` to one there if the user
/// agrees, or `yes` is set. Otherwise it prints the line to add.
fn load_definitions(path: &Path, folder: &Path, yes: bool) -> anyhow::Result<()> {
    let write = |source: String| {
        std::fs::write(path, source).with_context(|| format!("write {}", path.display()))
    };
    let by_hand = || {
        println!(
            "to load synth's definitions, add to {}:\n  {}",
            path.display(),
            script::library_line(folder)
        );
    };
    match script::luarc(path, folder) {
        Ok(script::Luarc::Loads) => {}
        Ok(script::Luarc::Missing(source)) => {
            write(source)?;
            println!("wrote {}", path.display());
        }
        Ok(script::Luarc::Lacks(source)) => {
            if yes || ask_luarc(folder)? {
                write(source)?;
                println!("added {} to {}", folder.display(), path.display());
            } else {
                by_hand();
            }
        }
        // the file is the user's to fix; the rest of the command goes on
        Err(error) => {
            eprintln!("error: {:#}", anyhow::Error::new(error));
            by_hand();
        }
    }
    Ok(())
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
        &mut std::io::stdout(),
    )?)
}

/// Prints the custom folder, or creates it with a folder per kind and
/// opens it in the user's editor.
fn custom(print_path: bool, sync: bool) -> anyhow::Result<()> {
    let dir = script::config()?.custom_dir.context(
        "no custom folder: set `custom_dir` in config.lua, or HOME, or APPDATA on Windows",
    )?;
    if print_path {
        println!("{}", dir.display());
        return Ok(());
    }
    for wrote in script::starters::write(&dir)? {
        println!("wrote {wrote}");
    }
    // without a MIDI system there is no device to capture
    if let Ok(devices) = synth::input::midi::devices() {
        for added in script::devices::capture(&dir, &devices)? {
            println!("added {added}");
        }
    }
    if let Some(folder) = script::install_custom_definitions(&dir)? {
        load_definitions(&dir.join(".luarc.json"), &folder, false)?;
    }
    let wrote = script::builtins::write(&dir)?;
    // a question needs someone at a terminal to answer it; a script or CI
    // run is told which copies are behind and left to decide later
    let asking = std::io::stdin().is_terminal();
    view::report::builtins_written(&wrote, asking);
    if asking {
        resolve_behind(&dir, &wrote)?;
    }
    if sync {
        return Ok(());
    }
    open_in_editor(&dir)
}

/// Asks about each edited copy whose built-in changed since it was written,
/// and overwrites or keeps it as answered.
fn resolve_behind(
    dir: &std::path::Path,
    wrote: &[(&str, script::builtins::Wrote)],
) -> anyhow::Result<()> {
    use script::builtins::{self, Wrote};
    use view::prompt::Choice;

    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout();
    // escape codes only for a terminal; crossterm also drops them for
    // NO_COLOR
    let color = output.is_terminal();
    for (name, outcome) in wrote {
        if *outcome != Wrote::KeptBehind {
            continue;
        }
        let Some(stale) = builtins::behind(dir, name)? else {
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
        match choice {
            Choice::Overwrite => {
                builtins::overwrite(dir, &stale)?;
                println!("overwrote {name} with the new default");
            }
            Choice::Keep => {
                builtins::keep(dir, &stale)?;
                println!("kept {name}");
            }
        }
    }
    Ok(())
}

/// After an update, runs `custom --sync` from the new binary at `exe`, so built-in
/// copies follow the new built-ins and edited ones are asked about. Only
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
        .status();
    match ran {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("synth custom --sync exited with {status}; run it again"),
        Err(error) => eprintln!("could not run synth custom --sync: {error}"),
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
fn lint(path: &std::path::Path, rate: u32, verbose: bool) -> anyhow::Result<ExitCode> {
    let config = script::config()?;
    if script::config_outdated()? {
        eprintln!("{}", view::report::OUTDATED);
    }
    let path = &script::scenes::resolve(path, config.custom_dir.as_deref())?;
    let scene = script::load(
        path,
        rate,
        config.custom_dir.as_deref(),
        config.instruments_warn,
    )?;
    let least = match verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    view::report::scene(path, &scene, rate, least);
    eprint!("{}", view::snippet::warnings(&scene));
    if scene.clean() {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

fn play(path: &std::path::Path, config: &synth::spec::Config) -> anyhow::Result<()> {
    let output = output::audio::open(config.buffer_frames)?;
    let sample_rate = output.sample_rate;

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

    // the device event already gave the rate and channels
    info!(events = notes, seconds, "playing");
    std::thread::sleep(Duration::from_secs_f64(seconds) + Duration::from_millis(300));

    faults.drain();

    // structured fields rather than a preformatted string, so the log is
    // queryable per counter; stderr shows the same event
    let snap = stats.snapshot();
    info!(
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
    Ok(())
}

#[cfg(test)]
mod tests;
