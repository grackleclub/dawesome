//! One starter file per custom kind, and starter scenes at the root, so a
//! new custom folder opens with something to copy. Each is written once:
//! the files are the user's from then on.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

use super::{builtins, Error};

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

/// The starter scenes, written to the folder's root.
const SCENES: [(&str, &str); 2] = [
    ("default.lua", include_str!("../../lua/custom/default.lua")),
    ("lick.lua", include_str!("../../lua/custom/lick.lua")),
];

/// Every starter as its path under the custom folder, and its source.
fn starters() -> impl Iterator<Item = (String, &'static str)> {
    let kinds = STARTERS
        .iter()
        .map(|(kind, file, source)| (format!("{kind}/{file}"), *source));
    let scenes = SCENES
        .iter()
        .map(|(file, source)| (file.to_string(), *source));
    kinds.chain(scenes)
}

/// Creates each kind folder under `custom` and writes each starter synth
/// has never written there, recording it in the root's `.base.sha256` so
/// one the user deletes stays deleted. Returns what it wrote, as
/// `kind/file.lua` or `file.lua`.
pub fn write(custom: &Path) -> Result<Vec<String>, Error> {
    for (kind, _, _) in STARTERS {
        let dir = custom.join(kind);
        fs::create_dir_all(&dir).map_err(|error| Error::io("create", &dir, error))?;
    }
    let mut bases = builtins::bases(custom);
    let mut wrote = Vec::new();
    for (file, source) in starters() {
        if bases.contains_key(&file) {
            continue;
        }
        let path = custom.join(&file);
        // create_new: a file of the user's, or a link, is never replaced
        let created = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path);
        let mut created = match created {
            Ok(created) => created,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(Error::io("create", &path, error)),
        };
        created
            .write_all(source.as_bytes())
            .map_err(|error| Error::io("write", &path, error))?;
        bases.insert(file.clone(), builtins::hash(source.as_bytes()));
        wrote.push(file);
    }
    if !wrote.is_empty() {
        builtins::save_bases(custom, &bases)?;
    }
    Ok(wrote)
}

#[cfg(test)]
mod tests;
