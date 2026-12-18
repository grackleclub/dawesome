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
    /// left as it is: rebuilt, it would not load the same, for `reason`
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
        Ok(source) if config::lacking(&source, &name)?.is_none() => Settings::Current,
        Ok(source) => {
            let rebuilt = config::rebuild(&source, &name)?;
            match (rebuilt.dropped.is_empty(), rebuilt.text) {
                (true, Ok(text)) => {
                    std::fs::write(&file, text)
                        .map_err(|error| Error::io("write", &file, error))?;
                    Settings::Updated
                }
                (true, Err(error)) => Settings::Unbuilt {
                    reason: format!("{error:#}"),
                },
                (false, _) => Settings::Kept {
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

/// The first line of `source` that sets `key`, a path such as `tui.poll`,
/// following the tables it is nested in.
fn line_of(source: &str, key: &str) -> Option<u32> {
    let want: Vec<&str> = key.split('.').collect();
    // each open table, by the key it was set to, or none
    let mut open: Vec<Option<String>> = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let code = code(line);
        let mut pending: Option<String> = None;
        let mut chars = code.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            match c {
                '{' => open.push(pending.take()),
                '}' => drop(open.pop()),
                c if c.is_alphabetic() || c == '_' => {
                    let mut end = i + c.len_utf8();
                    while let Some(&(j, c)) = chars.peek() {
                        if !(c.is_alphanumeric() || c == '_') {
                            break;
                        }
                        end = j + c.len_utf8();
                        chars.next();
                    }
                    let after = code[end..].trim_start();
                    if after.starts_with('=') && !after.starts_with("==") {
                        let name = &code[i..end];
                        let mut path: Vec<&str> =
                            open.iter().flatten().map(String::as_str).collect();
                        path.push(name);
                        if path == want {
                            return u32::try_from(index + 1).ok();
                        }
                        pending = Some(name.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// `line` without its comment, and with string contents blanked, which
/// hold no keys.
fn code(line: &str) -> String {
    let mut out = String::new();
    let mut quote = None;
    let mut escaped = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                match c {
                    _ if escaped => escaped = false,
                    '\\' => escaped = true,
                    _ if c == q => quote = None,
                    _ => {}
                }
                out.push(if quote.is_none() { c } else { ' ' });
            }
            None if c == '-' && chars.peek() == Some(&'-') => break,
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                }
                out.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
