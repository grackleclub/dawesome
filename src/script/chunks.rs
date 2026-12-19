//! Short names for the files a scene runs. Lua names a chunk's file in its
//! messages and tracebacks, and cuts a name over 60 bytes to `...tail`, so
//! each file is named from the scene's folder or the home folder, and
//! the name is mapped back to its path.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Room for the name within Lua's limit, which also counts `@` and the
/// terminating zero.
const MOST: usize = 58;

/// Kept on the Lua state as app data.
pub(super) struct Chunks {
    scene: Option<PathBuf>,
    custom: Option<PathBuf>,
    paths: RefCell<HashMap<String, String>>,
}

impl Chunks {
    pub(super) fn new(scene: Option<PathBuf>, custom: Option<PathBuf>) -> Self {
        Self {
            scene,
            custom,
            paths: RefCell::new(HashMap::new()),
        }
    }

    /// The home folder, when there is one.
    pub(super) fn home(&self) -> Option<&Path> {
        self.custom.as_deref()
    }

    /// The path a chunk name stands for, when it stands for one.
    pub(super) fn path(&self, id: &str) -> Option<String> {
        self.paths.borrow().get(id).cloned()
    }

    fn id(&self, path: &Path) -> String {
        let from = |base: &Option<PathBuf>, prefix: &str| {
            let rest = path.strip_prefix(base.as_ref()?).ok()?;
            Some(format!("{prefix}{}", rest.display()))
        };
        let shortest = [from(&self.scene, ""), from(&self.custom, "$DAWESOME_HOME/")]
            .into_iter()
            .flatten()
            .min_by_key(String::len);
        let mut id = shortest.unwrap_or_else(|| path.display().to_string());
        let mut paths = self.paths.borrow_mut();
        let full = path.display().to_string();
        if id.len() > MOST || paths.get(&id).is_some_and(|known| *known != full) {
            // the count keeps two files of one name apart
            let file = path
                .file_name()
                .map_or_else(String::new, |f| f.to_string_lossy().into());
            id = format!("{}/{file}", paths.len());
            if id.len() > MOST {
                id = paths.len().to_string();
            }
        }
        paths.insert(id.clone(), full);
        id
    }
}

/// The chunk name for the file at `path`, kept so it maps back.
pub(super) fn id(lua: &mlua::Lua, path: &Path) -> String {
    match lua.app_data_ref::<Chunks>() {
        Some(chunks) => chunks.id(path),
        None => path.display().to_string(),
    }
}

/// The path the chunk name `id` stands for, or `id` itself.
pub(super) fn path_of(lua: &mlua::Lua, id: &str) -> String {
    lua.app_data_ref::<Chunks>()
        .and_then(|chunks| chunks.path(id))
        .unwrap_or_else(|| id.to_string())
}

#[cfg(test)]
mod tests;
