use anyhow::Context;
use std::io::IsTerminal;
use std::time::Duration;

use super::args::{Args, Commands};
use super::events;
use dawesome::script;
use dawesome::spec::Severity;

// The log records every source at one level. stderr shows log events only
// with -v, drawn as `dawesome log` draws them; diagnostics reach it drawn by
// the sink instead. `log` reads the file, so it never opens it for
// writing; the TUI draws over stderr, so it shows them on its log pane,
// through the queue returned.
/// Also returns `settings.lua`'s config, when it loads.
pub(super) fn init(
    args: &Args,
) -> (
    Option<dawesome::log::queue::Queue>,
    Option<dawesome::spec::Config>,
) {
    use tracing_subscriber::filter::{filter_fn, FilterExt};
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::Layer;

    let command = args.subcommand();
    let verbose = args.verbose;
    let tui = matches!(command, Commands::Tui { .. });
    let shown = shown(verbose, command);
    fn stderr<S>(verbose: bool, shown: &str) -> impl Layer<S>
    where
        S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
    {
        tracing_subscriber::fmt::layer()
            .event_format(dawesome::view::log::stderr::Notices)
            .with_writer(std::io::stderr)
            .with_ansi(std::io::stderr().is_terminal())
            .with_filter(leveled(shown).and(filter_fn(move |meta| on_stderr(meta, verbose))))
    }
    let on_screen = verbose && !tui;
    if matches!(command, Commands::Log(_)) {
        let stderr = on_screen.then(|| stderr(verbose, &shown));
        tracing_subscriber::registry().with(stderr).init();
        return (None, None);
    }
    let settings = script::config().ok();
    let queue = settings.as_ref().map(|config| config.tui.log_queue);
    let config = settings.as_ref().map(|config| config.log);
    let env = std::env::var(dawesome::env::RUST_LOG)
        .ok()
        .filter(|env| tracing_subscriber::EnvFilter::try_new(env).is_ok());
    let recorded = match (args.log_level, env) {
        (Some(level), _) => level.name().to_string(),
        (None, Some(env)) => env,
        // a settings.lua that does not load records everything; the command
        // reports that error itself
        (None, None) => config
            .map_or(Severity::Debug, |c| c.level)
            .name()
            .to_string(),
    };
    let (file, unlogged) = match log_file(config) {
        Ok(file) => (Some(file), None),
        Err(e) => (None, Some(e)),
    };
    let file = file.map(|file| dawesome::log::layer(file).with_filter(leveled(&recorded)));
    // a settings.lua that does not load stops the TUI before it draws
    let (pane, queue) = match queue.filter(|_| tui) {
        Some(capacity) => {
            let (layer, queue) = dawesome::log::queue::queue(capacity);
            (Some(layer.with_filter(leveled(&shown))), Some(queue))
        }
        None => (None, None),
    };
    let stderr = on_screen.then(|| stderr(verbose, &shown));
    tracing_subscriber::registry()
        .with(file)
        .with(stderr)
        .with(pane)
        .init();
    if let Some(e) = unlogged {
        dawesome::log::unlogged(&format!("{e:#}"));
    }
    (queue, settings)
}

/// Whether stderr shows an event: only with -v, and never one the sink
/// draws.
fn on_stderr(meta: &tracing::Metadata, verbose: bool) -> bool {
    verbose
        && meta.target() != dawesome::diagnostic::events::TARGET
        && meta.name() != dawesome::diagnostic::DRAWN
}

/// What stderr and the TUI's pane show, as `RUST_LOG` directives.
fn shown(verbose: bool, command: &Commands) -> String {
    // the run's start is for the log, not the screen
    let mut shown = match verbose {
        true => Severity::Debug.name().to_string(),
        false => format!("{},{}=off", Severity::Info.name(), events::TARGET),
    };
    // `check` and the TUI show a scene's logging as its diagnostics
    if matches!(command, Commands::Check { .. } | Commands::Tui { .. }) {
        shown.push_str(",script=off");
    }
    shown
}

/// Events at `directives`, with other crates only at warn and above unless
/// a directive names them.
fn leveled<S>(directives: &str) -> impl tracing_subscriber::layer::Filter<S>
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
{
    use tracing_subscriber::filter::{filter_fn, FilterExt};

    let named = dawesome::log::named(directives);
    let filter = tracing_subscriber::EnvFilter::new(directives);
    let requested = filter
        .max_level_hint()
        .and_then(|hint| hint.into_level())
        .unwrap_or(tracing::Level::ERROR);
    filter.and(filter_fn(move |meta| {
        named
            .iter()
            .any(|target| meta.target().starts_with(target.as_str()))
            || dawesome::log::kept(meta.module_path(), *meta.level(), requested)
    }))
}

/// `$XDG_STATE_HOME/dawesome/log.jsonl`, else `~/.local/state/dawesome/log.jsonl`,
/// or `%APPDATA%\dawesome\log.jsonl` on Windows, rotated and pruned as
/// `config` keeps it, and opened to append.
fn log_file(config: Option<dawesome::spec::LogConfig>) -> anyhow::Result<std::fs::File> {
    let path = script::log_path()
        .context("no log directory: set XDG_STATE_HOME or HOME, or APPDATA on Windows")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    }
    // a settings.lua that does not load leaves the log as it is
    let keep = match config {
        Some(config) => dawesome::log::Keep {
            size: config.size_kb * 1024,
            age: Duration::from_secs(config.age_hours * 3600),
            strict: config.strict,
        },
        None => dawesome::log::Keep {
            size: u64::MAX,
            age: Duration::MAX,
            strict: false,
        },
    };
    dawesome::log::open(&path, &keep).with_context(|| format!("open {}", path.display()))
}

#[cfg(test)]
mod tests;
