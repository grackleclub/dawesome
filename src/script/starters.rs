//! One starter file per custom kind, written into an empty kind folder,
//! so a new custom folder opens with something to copy. The files are the
//! user's once written: a folder holding any `.lua` file gets nothing.

use std::fs;
use std::path::Path;

use super::Error;

/// Every kind's starter: the folder it goes in, its file, and its source.
const STARTERS: [(&str, &str, &str); 5] = [
    (
        "instruments",
        "lead.lua",
        include_str!("../../lua/custom/instruments/lead.lua"),
    ),
    (
        "effects",
        "lowpass.lua",
        include_str!("../../lua/custom/effects/lowpass.lua"),
    ),
    (
        "keyboards",
        "qwerty.lua",
        include_str!("../../lua/custom/keyboards/qwerty.lua"),
    ),
    (
        "tunings",
        "a440_12tet.lua",
        include_str!("../../lua/custom/tunings/a440_12tet.lua"),
    ),
    (
        "patterns",
        "lick.lua",
        include_str!("../../lua/custom/patterns/lick.lua"),
    ),
];

/// The starter scene, written to the folder's root.
const SCENE: (&str, &str) = ("lick.lua", include_str!("../../lua/custom/lick.lua"));

fn has_lua(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.path().extension().is_some_and(|ext| ext == "lua"))
    })
}

/// Creates each kind folder under `custom` and writes its starter into
/// those holding no Lua yet, so an older starter such as `example.lua`
/// stays the user's own, and the starter scene into a root holding no
/// scene. Returns what it wrote, as `kind/file.lua` or `file.lua`.
pub fn write(custom: &Path) -> Result<Vec<String>, Error> {
    let mut wrote = Vec::new();
    for (kind, file, source) in STARTERS {
        let dir = custom.join(kind);
        fs::create_dir_all(&dir).map_err(|error| Error::io("create", &dir, error))?;
        if has_lua(&dir) {
            continue;
        }
        let path = dir.join(file);
        fs::write(&path, source).map_err(|error| Error::io("write", &path, error))?;
        wrote.push(format!("{kind}/{file}"));
    }
    let (file, source) = SCENE;
    if super::scenes::names(custom)?.is_empty() {
        let path = custom.join(file);
        fs::write(&path, source).map_err(|error| Error::io("write", &path, error))?;
        wrote.push(file.to_string());
    }
    Ok(wrote)
}

#[cfg(test)]
mod tests;
