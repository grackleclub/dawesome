//! What an out-of-date settings.lua lacks: the options added since the
//! version it names.

use super::{lua, older, read, run, settings_path, since, write, Error};

/// The options a file older than this synth never names, and the version
/// it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lacking {
    pub since: Option<String>,
    /// by path, sorted
    pub options: Vec<String>,
}

/// What `source`, named `name`, lacks, or `None` when it is current: an
/// older version that names every option is current.
pub fn lacking(source: &str, name: &str) -> Result<Option<Lacking>, Error> {
    let lua = lua()?;
    let user = run(&lua, source, name)?;
    let since = since(&user, name)?;
    if !older(&lua, since.as_ref())? {
        return Ok(None);
    }
    // the template writes each option it knew, commented out at its default
    let named = run(&lua, &uncommented(source), name).unwrap_or(user);
    let mut options = Vec::new();
    write::absent(&write::options(&lua)?, &named, "", &mut options)?;
    if options.is_empty() {
        return Ok(None);
    }
    options.sort();
    Ok(Some(Lacking {
        since: since.map(|since| since.to_string()),
        options,
    }))
}

/// What the home folder's settings.lua lacks, when it is out of date.
pub fn lacking_now() -> Result<Option<Lacking>, Error> {
    let Some(path) = settings_path()? else {
        return Ok(None);
    };
    match read(&path)? {
        Some(source) => lacking(&source, &path.display().to_string()),
        None => Ok(None),
    }
}

/// `source` with each `-- key = value` line set.
pub(super) fn uncommented(source: &str) -> String {
    source
        .lines()
        .map(|line| {
            let indent = &line[..line.len() - line.trim_start().len()];
            match line.trim_start().strip_prefix("-- ") {
                Some(rest) if assignment(rest) => format!("{indent}{rest}\n"),
                _ => format!("{line}\n"),
            }
        })
        .collect()
}

/// Whether `text` starts `name =`.
fn assignment(text: &str) -> bool {
    let name = text.len()
        - text
            .trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_')
            .len();
    name > 0
        && !text.starts_with(|c: char| c.is_ascii_digit())
        && text[name..].trim_start().starts_with('=')
        && !text[name..].trim_start().starts_with("==")
}
