//! Stock files brought up to date by the record of what dawesome wrote:
//! one still as written is replaced by the new stock, or removed when
//! stock no longer has it; one the user changed, or never recorded, is
//! theirs and kept.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use super::{put, Error};
use crate::script::home::record::{hash, Record};

/// What [`sync`] did, or would do, to the stock files, by path.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Stocked {
    /// missing, so written
    pub added: Vec<String>,
    /// as written, and stock changed, so written again
    pub replaced: Vec<String>,
    /// as written, and gone from stock, so deleted
    pub removed: Vec<String>,
    /// left as they are, though stock changed
    pub kept: Vec<Kept>,
}

/// A file sync left as it is, which the user may want to look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub path: String,
    pub reason: Reason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// the user changed it, and stock changed since
    Edited,
    /// the user changed it, and stock no longer has it, so it is theirs
    Dropped,
    /// a home with no record yet, and it differs from stock
    Unrecorded,
}

/// Brings the files `stock` names in `home` up to date, and the record
/// with them. A file that differs from stock is replaced only when the
/// record shows it as written. An edited file is reported once per stock
/// change: its record moves on to the new stock. With `dry`, says what it
/// would do and writes nothing.
pub(super) fn sync(home: &Path, stock: &[(&str, &str)], dry: bool) -> Result<Stocked, Error> {
    let found = Record::read(home)?;
    let first = found.is_none();
    let mut record = found.unwrap_or_default();
    let mut out = Stocked::default();
    for &(path, source) in stock {
        let file = home.join(path);
        let meta = match file.symlink_metadata() {
            Ok(meta) => meta,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if !dry {
                    if let Some(dir) = file.parent() {
                        fs::create_dir_all(dir).map_err(|error| Error::io("create", dir, error))?;
                    }
                    fs::write(&file, source).map_err(|error| Error::io("write", &file, error))?;
                }
                record.set(path, source);
                out.added.push(path.to_string());
                continue;
            }
            Err(error) => return Err(Error::io("read", &file, error)),
        };
        // a link or a folder is the user's
        if !meta.is_file() {
            continue;
        }
        let bytes = fs::read(&file).map_err(|error| Error::io("read", &file, error))?;
        if bytes == source.as_bytes() {
            record.set(path, source);
            continue;
        }
        let new = hash(source);
        match record.get(path) {
            None if first => out.kept.push(kept(path, Reason::Unrecorded)),
            None => {}
            Some(written) if written == hash(&bytes) => {
                if !dry {
                    put(&file, source.as_bytes(), &meta.permissions())?;
                }
                record.set(path, source);
                out.replaced.push(path.to_string());
            }
            Some(written) if written == new => {}
            Some(_) => {
                out.kept.push(kept(path, Reason::Edited));
                record.set(path, source);
            }
        }
    }
    let dropped: Vec<String> = record
        .paths()
        .filter(|path| !stock.iter().any(|(stock, _)| stock == path))
        .map(str::to_string)
        .collect();
    for path in dropped {
        let file = home.join(&path);
        let written = record.get(&path).unwrap_or_default().to_string();
        record.remove(&path);
        match file.symlink_metadata() {
            Ok(meta) if meta.is_file() => {}
            Ok(_) => continue,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(Error::io("read", &file, error)),
        }
        let bytes = fs::read(&file).map_err(|error| Error::io("read", &file, error))?;
        if hash(&bytes) != written {
            out.kept.push(kept(&path, Reason::Dropped));
            continue;
        }
        if !dry {
            fs::remove_file(&file).map_err(|error| Error::io("remove", &file, error))?;
        }
        out.removed.push(path);
    }
    if !dry {
        record.write(home)?;
    }
    Ok(out)
}

fn kept(path: &str, reason: Reason) -> Kept {
    Kept {
        path: path.to_string(),
        reason,
    }
}

#[cfg(test)]
mod tests;
