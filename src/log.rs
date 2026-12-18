//! `log.jsonl`. Every session appends to it, and each start rotates a
//! full one aside and prunes old ones; [`read`] is `synth log`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tracing_subscriber::fmt::MakeWriter;

pub mod notice;
pub mod queue;
pub mod read;

use tracing::warn;

/// The event name of notices a command raises for the person running it,
/// which reach stderr from every command and the log when one is open.
/// The target stays the subject, so routing goes by name.
pub const CLI: &str = "cli";

/// Whether an event at `level` from `module_path` is kept when `requested`
/// is asked for: synth's own at `requested`, and every other crate's (ureq,
/// rustls, cpal) only at warn and above, whatever is asked.
pub fn kept(module_path: Option<&str>, level: tracing::Level, requested: tracing::Level) -> bool {
    let own = module_path.is_some_and(|path| path == "synth" || path.starts_with("synth::"));
    level <= requested && (own || level <= tracing::Level::WARN)
}

/// The targets `directives`, written as `RUST_LOG` is, names; an event
/// under one is left to its directive rather than to [`kept`].
pub fn named(directives: &str) -> Vec<String> {
    let levels = ["trace", "debug", "info", "warn", "error", "off"];
    directives
        .split(',')
        .filter_map(|directive| {
            let (target, level) = match directive.split_once('=') {
                Some((target, level)) => (target, Some(level)),
                None => (directive, None),
            };
            let target = target.split('[').next().unwrap_or_default().trim();
            let bare = level.is_none() && levels.contains(&target.to_lowercase().as_str());
            (!target.is_empty() && !bare).then(|| target.to_string())
        })
        .collect()
}

/// An OS log, `source`, read through `program`, is not shown.
pub(crate) fn left_out(source: &str, program: &str, why: &read::Unread) {
    let reason = match why {
        read::Unread::NotFound => "not found",
        read::Unread::NoOutput => "gave no output",
        read::Unread::NotStarted(_) => "did not start",
        read::Unread::Failed { .. } => "failed",
    };
    match why {
        read::Unread::NotFound | read::Unread::NoOutput => {
            warn!(target: "log", source, program, reason, "left out");
        }
        read::Unread::NotStarted(error) => {
            warn!(target: "log", source, program, reason, error, "left out");
        }
        read::Unread::Failed { status, error } => warn!(
            target: "log",
            source,
            program,
            reason,
            status,
            error,
            "left out"
        ),
    }
}

/// The log file did not open, so this command records nothing: drawn,
/// since it cannot be logged.
pub fn unlogged(error: &str) {
    crate::view::diagnostics::emit(&[crate::diagnostic::Diagnostic::from(
        crate::diagnostic::Cli::Unlogged {
            error: error.to_string(),
        },
    )]);
}

/// The JSON layer the file gets, writing to `writer`.
pub fn layer<S, W>(writer: W) -> impl tracing_subscriber::Layer<S>
where
    S: tracing::Subscriber + for<'span> tracing_subscriber::registry::LookupSpan<'span>,
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    tracing_subscriber::fmt::layer().json().with_writer(writer)
}

/// How much of the log is kept: `log` in `settings.lua`.
#[derive(Clone, Copy, Debug)]
pub struct Keep {
    /// bytes kept, the current file included; the current file rotates
    /// once it alone reaches this
    pub size: u64,
    /// how long a rotated file is kept after its last write
    pub age: Duration,
    /// true: a rotated file goes once past either bound; false: only once
    /// past both
    pub strict: bool,
}

/// Open `path` to append, first rotating it when full and pruning the
/// rotated files `keep` no longer holds.
pub fn open(path: &Path, keep: &Keep) -> io::Result<File> {
    open_at(path, keep, SystemTime::now())
}

fn open_at(path: &Path, keep: &Keep, now: SystemTime) -> io::Result<File> {
    rotate(path, keep.size, now);
    prune(path, keep, now);
    OpenOptions::new().create(true).append(true).open(path)
}

/// Renames a full `path` aside, so a process still writing it loses
/// nothing. A rename that fails, as on Windows while another synth has the
/// file open, or whose name is taken, waits for the next start.
fn rotate(path: &Path, size: u64, now: SystemTime) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if meta.len() == 0 || meta.len() < size {
        return;
    }
    let Some(aside) = rotated_name(path, now) else {
        return;
    };
    if !aside.exists() {
        let _ = fs::rename(path, aside);
    }
}

/// `log.<ms>.jsonl` beside `log.jsonl`, the ms since the epoch padded so
/// names sort by time.
fn rotated_name(path: &Path, now: SystemTime) -> Option<PathBuf> {
    let ms = now.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_millis();
    let (stem, ext) = (path.file_stem()?, path.extension()?);
    let name = format!("{}.{ms:013}.{}", stem.to_str()?, ext.to_str()?);
    Some(path.with_file_name(name))
}

/// The files `path` was rotated to, oldest first.
pub fn rotated(path: &Path) -> Vec<PathBuf> {
    let (Some(dir), Some(stem), Some(ext)) = (
        path.parent(),
        path.file_stem().and_then(|s| s.to_str()),
        path.extension().and_then(|s| s.to_str()),
    ) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let (prefix, suffix) = (format!("{stem}."), format!(".{ext}"));
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|file| {
            file.file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix(&prefix))
                .and_then(|rest| rest.strip_suffix(&suffix))
                .is_some_and(|ms| !ms.is_empty() && ms.bytes().all(|b| b.is_ascii_digit()))
        })
        .collect();
    files.sort();
    files
}

/// Removes rotated files, oldest first, that `keep` no longer holds. A
/// file that cannot be removed now is tried again at the next start.
fn prune(path: &Path, keep: &Keep, now: SystemTime) {
    let files: Vec<(PathBuf, fs::Metadata)> = rotated(path)
        .into_iter()
        .filter_map(|file| fs::metadata(&file).ok().map(|meta| (file, meta)))
        .collect();
    let current = fs::metadata(path).map_or(0, |meta| meta.len());
    let mut total = current + files.iter().map(|(_, meta)| meta.len()).sum::<u64>();
    for (file, meta) in files {
        let old = meta
            .modified()
            .ok()
            .and_then(|written| now.duration_since(written).ok())
            .is_some_and(|age| age > keep.age);
        let big = total > keep.size;
        let pruned = match keep.strict {
            true => old || big,
            false => old && big,
        };
        if pruned && fs::remove_file(&file).is_ok() {
            total -= meta.len();
        }
    }
}

/// How often [`tail`] looks for more of the file.
const POLL: Duration = Duration::from_millis(250);

/// Each line of the files `file` was rotated to, oldest first, then of
/// `file`; and where in `file` the last whole line ends, for [`tail`].
pub fn lines(file: &Path) -> io::Result<(Vec<String>, u64)> {
    let mut lines = Vec::new();
    for rotated in rotated(file) {
        history(&rotated, &mut |text| {
            lines.push(text.to_string());
            Ok(())
        })?;
    }
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    // a line still being written is left to the tail
    let whole = bytes
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |end| end + 1);
    lines.extend(
        String::from_utf8_lossy(&bytes[..whole])
            .lines()
            .map(str::to_string),
    );
    Ok((lines, whole as u64))
}

/// Each line of the rotated file at `path`; one removed meanwhile has
/// none.
fn history(path: &Path, line: &mut impl FnMut(&str) -> io::Result<()>) -> io::Result<()> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for text in String::from_utf8_lossy(&bytes).lines() {
        line(text)?;
    }
    Ok(())
}

/// Follows `path` from byte `from` as `tail -F` does: through its
/// absence, and from the start again once a new session rotates it,
/// until `line` fails.
pub fn tail(
    path: &Path,
    from: u64,
    mut line: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    let mut at = from;
    let mut partial = Vec::new();
    loop {
        match File::open(path) {
            Ok(mut file) => {
                let len = file.metadata()?.len();
                let start = match at <= len {
                    true => at,
                    false => {
                        partial.clear();
                        0
                    }
                };
                file.seek(SeekFrom::Start(start))?;
                let mut read = Vec::new();
                file.read_to_end(&mut read)?;
                at = start + read.len() as u64;
                partial.extend_from_slice(&read);
                while let Some(end) = partial.iter().position(|&b| b == b'\n') {
                    let text: Vec<u8> = partial.drain(..=end).collect();
                    line(String::from_utf8_lossy(&text[..end]).trim_end_matches('\r'))?;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => at = 0,
            Err(e) => return Err(e),
        }
        std::thread::sleep(POLL);
    }
}

#[cfg(test)]
mod tests;
