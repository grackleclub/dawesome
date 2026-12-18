//! The home folder brought up to date without losing anything: every
//! missing stock file added, and an out-of-date settings.lua given the
//! newer options with the user's values kept.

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
        Ok(source) if config::lacking(&source, &name)?.is_none() => Settings::Current,
        Ok(source) => {
            let rebuilt = config::rebuild(&source, &name)?;
            match rebuilt.dropped.is_empty() {
                true => {
                    std::fs::write(&file, rebuilt.text?)
                        .map_err(|error| Error::io("write", &file, error))?;
                    Settings::Updated
                }
                false => Settings::Kept {
                    dropped: rebuilt
                        .dropped
                        .into_iter()
                        .map(|key| Dropped {
                            line: line_of(&source, &key),
                            key,
                        })
                        .collect(),
                },
            }
        }
    };
    Ok(Synced { added, settings })
}

/// The first line of `source` that sets `key`'s last part, outside a
/// comment.
fn line_of(source: &str, key: &str) -> Option<u32> {
    let leaf = key.rsplit('.').next()?;
    let index = source.lines().position(|line| {
        let code = line.split("--").next().unwrap_or_default();
        crate::diagnostic::column(code, leaf).is_some()
    })?;
    u32::try_from(index + 1).ok()
}

#[cfg(test)]
mod tests;
