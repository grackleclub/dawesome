//! Scenes in the home folder's `scene/`, played by name: `dawesome play lick`
//! is `scene/lick.lua`. `settings` is `settings.lua`, never a scene.

use std::path::{Path, PathBuf};

use super::{config::SETTINGS, Error, ErrorKind};

/// The folder scenes are played from by name.
pub const DIR: &str = "scene";
/// What a bare `dawesome tui` plays, in the home folder.
pub const DEFAULT: &str = "scene/default.lua";

/// The file `path` names, for every command: `path` itself when it
/// exists, is absolute, or starts `./` or `../`; else, for a bare name
/// other than `settings`, `scene/NAME.lua` in `home`, and for a path with
/// folders, or a bare file that is no Lua (`README.md`, `.luarc.json`),
/// that file in `home`.
pub fn resolve(path: &Path, home: Option<&Path>) -> Result<PathBuf, Error> {
    if path.exists() {
        return Ok(path.to_path_buf());
    }
    let named = matches!(
        path.components().next(),
        Some(std::path::Component::Normal(_))
    );
    let Some(home) = home.filter(|_| named) else {
        return Err(ErrorKind::NoHomeFile {
            name: path.display().to_string(),
            looked: vec![path.to_path_buf()],
            have: None,
            error: None,
        }
        .into());
    };
    let dotfile = path.to_string_lossy().starts_with('.');
    let other = path.extension().is_some_and(|ext| ext != "lua");
    if path.components().count() > 1 || dotfile || other {
        return super::home::find(home, path);
    }
    let file = match path.extension().is_some_and(|ext| ext == "lua") {
        true => path.to_path_buf(),
        false => path.with_extension("lua"),
    };
    if file == Path::new(SETTINGS) {
        return Err(ErrorKind::ReservedScene {
            name: path.display().to_string(),
        }
        .into());
    }
    let scenes = home.join(DIR);
    let found = scenes.join(file);
    if found.is_file() {
        return Ok(found);
    }
    Err(ErrorKind::NoScene {
        name: path.display().to_string(),
        custom: scenes.clone(),
        have: names(&scenes)?,
    }
    .into())
}

/// The scenes in `scenes`, by name, sorted.
pub fn names(scenes: &Path) -> Result<Vec<String>, Error> {
    let entries = match std::fs::read_dir(scenes) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io("reading", scenes, error)),
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "lua"))
        .filter_map(|path| path.file_stem()?.to_str().map(str::to_string))
        .collect();
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests;
