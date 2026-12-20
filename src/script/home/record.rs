//! The record of stock files: each one dawesome wrote into the home folder,
//! by path, with the hash of the stock version it wrote. A file whose hash
//! still matches is stock the user never edited, so sync may replace or
//! remove it. One `sha256sum` line per file, so `sha256sum -c` reads it.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path};

use sha2::{Digest, Sha256};

use crate::script::Error;

/// The record's file in the home folder.
pub const RECORD: &str = ".stock.sha256";

/// Each recorded stock file's hash, by its `/`-separated path.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Record(BTreeMap<String, String>);

/// The SHA-256 of `bytes`, as lowercase hex.
pub fn hash(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Record {
    /// The record in `home`; none when it has none. A line naming a path
    /// outside the folder is left out, so sync never reaches past it.
    pub fn read(home: &Path) -> Result<Option<Self>, Error> {
        let file = home.join(RECORD);
        let text = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Error::io("read", &file, error)),
        };
        let entries = text
            .lines()
            .filter_map(|line| line.split_once("  "))
            .filter(|(_, path)| inside(path))
            .map(|(hash, path)| (path.to_string(), hash.to_string()))
            .collect();
        Ok(Some(Self(entries)))
    }

    /// Writes the record into `home`, sorted by path.
    pub fn write(&self, home: &Path) -> Result<(), Error> {
        let file = home.join(RECORD);
        let text: String = self
            .0
            .iter()
            .map(|(path, hash)| format!("{hash}  {path}\n"))
            .collect();
        fs::write(&file, text).map_err(|error| Error::io("write", &file, error))
    }

    /// The hash recorded for `path`.
    pub fn get(&self, path: &str) -> Option<&str> {
        self.0.get(path).map(String::as_str)
    }

    /// Records `path` as holding `source`.
    pub fn set(&mut self, path: &str, source: impl AsRef<[u8]>) {
        self.0.insert(path.to_string(), hash(source));
    }

    pub fn remove(&mut self, path: &str) {
        self.0.remove(path);
    }

    /// Every recorded path.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

/// Whether `path` stays inside the folder it is joined to.
fn inside(path: &str) -> bool {
    let path = Path::new(path);
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}
