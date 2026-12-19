//! One form for every path a person reads: from the working folder when
//! under it, else with `~` for HOME.

use std::path::Path;

/// `path` as it is drawn.
pub fn shown(path: &Path) -> String {
    let cwd = std::env::current_dir().ok();
    let home = crate::install::absolute(crate::env::HOME);
    shown_from(path, cwd.as_deref(), home.as_deref())
}

fn shown_from(path: &Path, cwd: Option<&Path>, home: Option<&Path>) -> String {
    match cwd.and_then(|cwd| path.strip_prefix(cwd).ok()) {
        Some(rest) if !rest.as_os_str().is_empty() => rest.display().to_string(),
        _ => crate::install::location(path, home, cfg!(windows)),
    }
}

#[cfg(test)]
mod tests;
