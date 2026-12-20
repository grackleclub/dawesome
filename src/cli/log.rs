use anyhow::Context;
use std::io::IsTerminal;

use super::args::LogArgs;
use dawesome::view::format::{self, Format};
use dawesome::{script, view};

/// Writes the log as `dawesome log` reads it: to `report.jsonl` beside the
/// log, printing its path, or to `args.out`, where `-` is stdout; with
/// `--follow` and no `--out`, to stdout as each entry comes. JSON is one
/// entry a line, TOML one `[[event]]` table each, and a terminal gets
/// [`view::log::line`]s unless `--json` or `--toml` is given.
pub(super) fn run(args: &LogArgs, format: Format) -> anyhow::Result<()> {
    use std::io::Write;

    let file = script::log_path()
        .context("no log directory: set XDG_STATE_HOME or HOME, or APPDATA on Windows")?;
    let options = dawesome::log::read::Options {
        follow: args.follow,
        since: args.since,
        until: args.until,
        skip: dawesome::log::read::Skip {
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
    super::show::check(args.show, target.as_deref())?;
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
    let read = dawesome::log::read::read(&file, &options, |entry| {
        match (format, shown) {
            (Format::Toml, _) => write!(out, "{}", view::log::toml(entry))?,
            (_, true) => writeln!(out, "{}", view::log::line(entry, &zone))?,
            (_, false) => writeln!(out, "{}", serde_json::to_string(entry)?)?,
        }
        match args.follow {
            true => out.flush(),
            false => Ok(()),
        }
    })
    .and_then(|()| out.flush());
    match read {
        // `dawesome log | head` ends here
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => return Ok(()),
        other => other.with_context(|| format!("read {}", file.display()))?,
    }
    if let Some(path) = target {
        format::print_text(&format!("{}\n", path.display()))?;
        if args.show {
            if let Err((program, error)) = super::show::show(&path) {
                super::events::show_failed(program, &error);
            }
        }
    }
    Ok(())
}

/// Whether `dawesome log` draws lines: for a terminal on stdout, unless
/// JSON or TOML is asked for.
pub(super) fn pretty(format: Format, stdout: bool, terminal: bool) -> bool {
    format == Format::Pretty && stdout && terminal
}
