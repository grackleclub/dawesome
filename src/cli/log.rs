use anyhow::Context;
use std::io::IsTerminal;

use super::args::LogArgs;
use synth::view::format::{self, Format};
use synth::{script, view};

/// Writes the log as `synth log` reads it: to `report.jsonl` beside the
/// log, printing its path, or to `args.out`, where `-` is stdout; with
/// `--follow` and no `--out`, to stdout as each entry comes. JSON is one
/// entry a line, TOML one `[[event]]` table each, and a terminal gets
/// [`view::log::line`]s.
pub(super) fn run(args: &LogArgs, format: Format) -> anyhow::Result<()> {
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
pub(super) fn pretty(format: Format, stdout: bool, terminal: bool) -> bool {
    format != Format::Toml && stdout && terminal
}
