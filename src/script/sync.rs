//! The home folder brought up to date without losing anything: every
//! missing stock file added, stock the user never edited replaced or
//! removed as stock changed, and an out-of-date settings.lua written again
//! from its values, the file it replaces kept as settings.lua.bak.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::{config, home, Error, SETTINGS};
pub use config::Refusal;
pub use stock::{Kept, Reason};

mod stock;

/// Where the settings.lua a rewrite replaced is kept, beside it.
pub const BACKUP: &str = "settings.lua.bak";

/// What [`sync`] did, or would do.
#[derive(Debug)]
pub struct Synced {
    /// stock files written, by path in the home folder
    pub added: Vec<String>,
    /// stock files as dawesome wrote them, written again with new stock
    pub replaced: Vec<String>,
    /// stock files as dawesome wrote them, deleted as stock dropped them
    pub removed: Vec<String>,
    /// stock files left as the user has them, though stock changed
    pub kept: Vec<Kept>,
    pub settings: Settings,
}

/// What became of settings.lua.
#[derive(Debug)]
pub enum Settings {
    Current,
    /// there was none, so the template was written
    Added,
    /// written again, naming `added`, the options it lacked, by path
    Rewrote {
        added: Vec<String>,
    },
    /// left as it is: writing it again would drop these keys
    Kept {
        dropped: Vec<Dropped>,
    },
    /// left as it is: it cannot be written again safely, for `reason`
    Refused {
        reason: Refusal,
    },
}

/// A key in settings.lua this version has no option for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    /// by path, as `tui.poll`
    pub key: String,
    /// where the file sets it, when that can be found
    pub line: Option<u32>,
}

/// Brings the home folder `dir` up to date, making it when missing. A
/// stock file is replaced or removed only as dawesome wrote it, by the
/// record. With `dry`, says what it would do and writes nothing.
pub fn sync(dir: &Path, dry: bool) -> Result<Synced, Error> {
    let stocked = match (dry, home::fresh(dir)?) {
        (true, true) => stock::Stocked {
            added: home::STOCK
                .iter()
                .map(|(path, _)| path.to_string())
                .collect(),
            ..Default::default()
        },
        (false, true) => stock::Stocked {
            added: home::ready(dir)?,
            ..Default::default()
        },
        (_, false) => {
            let stocked = stock::sync(dir, &home::STOCK, dry)?;
            if !dry {
                home::refresh(dir)?;
            }
            stocked
        }
    };
    let file = dir.join(SETTINGS);
    let name = file.display().to_string();
    let settings = match std::fs::read_to_string(&file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if !dry {
                std::fs::write(&file, config::template()?)
                    .map_err(|error| Error::io("write", &file, error))?;
            }
            Settings::Added
        }
        Err(error) => return Err(Error::io("reading", &file, error)),
        Ok(source) => match config::rewrite(&source, &name)? {
            config::Rewritten::Current => Settings::Current,
            config::Rewritten::Updated { text, added } => {
                let target = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
                let perms = std::fs::metadata(&target)
                    .map_err(|error| Error::io("reading", &target, error))?
                    .permissions();
                if perms.readonly() || !writable(&target) {
                    Settings::Refused {
                        reason: Refusal::Unwritable,
                    }
                } else {
                    if !dry {
                        put(&dir.join(BACKUP), source.as_bytes(), &perms)?;
                        put(&target, text.as_bytes(), &perms)?;
                    }
                    Settings::Rewrote { added }
                }
            }
            config::Rewritten::Refused(reason) => Settings::Refused { reason },
            config::Rewritten::Dropped(keys) => Settings::Kept {
                dropped: keys
                    .into_iter()
                    .map(|key| Dropped {
                        line: key_line(&source, &key),
                        key,
                    })
                    .collect(),
            },
        },
    };
    Ok(Synced {
        added: stocked.added,
        replaced: stocked.replaced,
        removed: stocked.removed,
        kept: stocked.kept,
        settings,
    })
}

/// Writes `bytes` over `path` all at once, with `perms`: to a file beside
/// it, synced to disk, then renamed over it. The file beside it is removed
/// on any failure.
fn put(path: &Path, bytes: &[u8], perms: &std::fs::Permissions) -> Result<(), Error> {
    let beside = temp(path);
    let written = (|| -> std::io::Result<()> {
        // one left by a run that died
        let _ = std::fs::remove_file(&beside);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            options.mode(perms.mode());
        }
        let mut out = options.open(&beside)?;
        // the mode above is masked by the umask
        out.set_permissions(perms.clone())?;
        out.write_all(bytes)?;
        out.sync_all()?;
        drop(out);
        std::fs::rename(&beside, path)
    })();
    written.map_err(|error| {
        let _ = std::fs::remove_file(&beside);
        Error::io("write", path, error)
    })
}

/// Whether this user may write `path`, whatever its mode says: a file
/// another user owns may have a writable mode. Opening it changes nothing.
fn writable(path: &Path) -> bool {
    std::fs::OpenOptions::new().append(true).open(path).is_ok()
}

/// The file `put` writes beside `path` first.
fn temp(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(".{name}.sync"))
}

/// The line, from 1, that sets `key`, a path such as `tui.poll`: each part
/// of it found as `name =`, after the line that set the part before.
fn key_line(source: &str, key: &str) -> Option<u32> {
    let lines: Vec<&str> = source.lines().collect();
    let mut from = 0;
    for part in key.split('.') {
        from += lines[from..].iter().position(|line| sets(line, part))? + 1;
    }
    u32::try_from(from).ok()
}

/// Whether `line`, before any comment, sets `name`.
fn sets(line: &str, name: &str) -> bool {
    let code = line.split("--").next().unwrap_or_default();
    let named = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    code.match_indices(name).any(|(at, _)| {
        let rest = code[at + name.len()..].trim_start();
        !named(code[..at].chars().next_back()) && rest.starts_with('=') && !rest.starts_with("==")
    })
}

#[cfg(test)]
mod tests;
