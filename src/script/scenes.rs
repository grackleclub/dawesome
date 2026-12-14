//! Scenes at the custom folder's root, played by name: `synth play lick`
//! is `lick.lua` there.

use std::path::{Path, PathBuf};

use super::{builtins, Error, ErrorKind};

/// The scene `path` names: `path` itself when it exists, else, for a bare
/// name, `NAME.lua` at the root of `custom`.
pub fn resolve(path: &Path, custom: Option<&Path>) -> Result<PathBuf, Error> {
    if path.exists() {
        return Ok(path.to_path_buf());
    }
    let bare = path.components().count() == 1;
    let (Some(custom), true) = (custom, bare) else {
        return Ok(path.to_path_buf());
    };
    let file = match path.extension().is_some_and(|ext| ext == "lua") {
        true => path.to_path_buf(),
        false => path.with_extension("lua"),
    };
    let found = custom.join(file);
    if found.is_file() {
        return Ok(found);
    }
    Err(ErrorKind::NoScene {
        name: path.display().to_string(),
        custom: custom.to_path_buf(),
        have: names(custom)?,
    }
    .into())
}

/// What a bare `synth tui` plays: `default.lua` at the root of `custom`
/// when there is one, else the built-in.
pub fn default(custom: Option<&Path>) -> Option<PathBuf> {
    custom
        .map(|custom| custom.join("default.lua"))
        .filter(|path| path.is_file())
}

/// The scenes at the root of `custom`, by name, sorted.
pub fn names(custom: &Path) -> Result<Vec<String>, Error> {
    let entries = match std::fs::read_dir(custom) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io("reading", custom, error)),
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "lua"))
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name != builtins::GLOBALS)
        })
        .filter_map(|path| path.file_stem()?.to_str().map(str::to_string))
        .collect();
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests;
