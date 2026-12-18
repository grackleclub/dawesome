//! The home folder brought up to date without losing anything: every
//! missing stock file added, and an out-of-date settings.lua given the
//! newer options in place, every other byte of it kept.

use std::path::Path;

use super::{config, home, Error, SETTINGS};

/// What [`sync`] did.
#[derive(Debug, PartialEq)]
pub struct Synced {
    /// stock files written, by path in the home folder
    pub added: Vec<String>,
    pub settings: Settings,
}

/// What became of settings.lua.
#[derive(Debug, PartialEq)]
pub enum Settings {
    Current,
    /// there was none, so the template was written
    Added,
    /// the newer options were added
    Updated,
    /// left as it is: adding the newer options would drop these keys
    Kept {
        dropped: Vec<Dropped>,
    },
    /// left as it is: it cannot be added to safely, for `reason`
    Unbuilt {
        reason: String,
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
/// file already there is never replaced.
pub fn sync(dir: &Path) -> Result<Synced, Error> {
    let mut added = home::ready(dir)?;
    for path in home::missing(dir) {
        if home::restore(dir, path, || false)? == Some(home::Restored::Written) {
            added.push(path.to_string());
        }
    }
    let file = dir.join(SETTINGS);
    let name = file.display().to_string();
    let settings = match std::fs::read_to_string(&file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::write(&file, config::template()?)
                .map_err(|error| Error::io("write", &file, error))?;
            Settings::Added
        }
        Err(error) => return Err(Error::io("reading", &file, error)),
        Ok(source) => match config::patch(&source, &name)? {
            config::Patched::Current => Settings::Current,
            config::Patched::Updated(text) => {
                replace(&file, &text)?;
                Settings::Updated
            }
            config::Patched::Unsafe(reason) => Settings::Unbuilt { reason },
            config::Patched::Dropped(keys) => Settings::Kept {
                dropped: keys
                    .into_iter()
                    .map(|key| Dropped {
                        line: config::key_line(&source, &key),
                        key,
                    })
                    .collect(),
            },
        },
    };
    Ok(Synced { added, settings })
}

/// Writes `text` over `file` all at once: to a file beside it, then
/// renamed over it. A symlink keeps pointing at its target, which is what
/// is replaced.
fn replace(file: &Path, text: &str) -> Result<(), Error> {
    let target = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let beside = target.with_file_name(format!(".{name}.sync"));
    std::fs::write(&beside, text).map_err(|error| Error::io("write", &beside, error))?;
    std::fs::rename(&beside, &target).map_err(|error| Error::io("rename", &beside, error))
}

#[cfg(test)]
mod tests;
