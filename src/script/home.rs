//! The home folder, `DAWESOME_HOME`: settings.lua and every module a scene
//! requires. Stock files are written, and recorded, when dawesome creates
//! the folder; nothing is written into it later unasked, so a file the
//! user deletes stays deleted until a sync. Without a home folder, the
//! stock files are read from the binary.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use super::{Error, MODULES};

pub mod events;
pub mod record;

/// The folder per kind of module, created in every home folder.
pub const KINDS: [&str; 14] = [
    "scene",
    "instrument",
    "envelope",
    "keyboard",
    "layout",
    "wave",
    "slope",
    "temperament",
    "tuning",
    "system",
    "scale",
    "pattern",
    "effect",
    "device",
];

/// The folders whose files are values, as `daw.wave.sine` is
/// `wave/sine.lua`. Scenes are played, never indexed.
pub const FOLDERS: [&str; 13] = [
    "instrument",
    "envelope",
    "keyboard",
    "layout",
    "wave",
    "slope",
    "temperament",
    "tuning",
    "system",
    "scale",
    "pattern",
    "effect",
    "device",
];

/// The editor types, generated from the binary.
pub const META: &str = ".meta.lua";

/// `lua/stock/`, embedded whole: every file in it is a stock file.
static STOCK_DIR: include_dir::Dir<'static> =
    include_dir::include_dir!("$CARGO_MANIFEST_DIR/lua/stock");

/// Every stock file: its path in the home folder, `/`-separated, and its
/// source, sorted by path.
pub static STOCK: std::sync::LazyLock<Vec<(&'static str, &'static str)>> =
    std::sync::LazyLock::new(|| {
        fn walk(
            dir: &'static include_dir::Dir<'static>,
            out: &mut Vec<(&'static str, &'static str)>,
        ) {
            for entry in dir.entries() {
                match entry {
                    include_dir::DirEntry::Dir(dir) => walk(dir, out),
                    include_dir::DirEntry::File(file) => {
                        let (Some(path), Some(source)) =
                            (file.path().to_str(), file.contents_utf8())
                        else {
                            continue;
                        };
                        // written by `dawesome edit`, merged with the user's own
                        if path != ".luarc.json" {
                            out.push((path, source));
                        }
                    }
                }
            }
        }
        let mut out = Vec::new();
        walk(&STOCK_DIR, &mut out);
        out.sort_unstable();
        out
    });

/// The stock source at `path`, `/`-separated, for a build or an
/// environment with no home folder.
pub(super) fn stock(path: &str) -> Option<&'static str> {
    STOCK
        .iter()
        .find(|(stock, _)| *stock == path)
        .map(|(_, source)| *source)
}

/// Readies the home folder at `home`. A folder that does not exist yet,
/// or is empty, is created with a folder per kind and every stock file,
/// each recorded; an existing one gets nothing but a current `.meta.lua`.
/// Returns the stock files it wrote.
pub fn ready(home: &Path) -> Result<Vec<String>, Error> {
    let wrote = if fresh(home)? {
        for kind in KINDS {
            let dir = home.join(kind);
            fs::create_dir_all(&dir).map_err(|error| Error::io("create", &dir, error))?;
        }
        let wrote = write(home, &STOCK)?;
        let mut record = record::Record::default();
        for path in &wrote {
            record.set(path, stock(path).unwrap_or_default());
        }
        record.write(home)?;
        wrote
    } else {
        Vec::new()
    };
    refresh(home)?;
    Ok(wrote)
}

/// Writes each of `files` into `home` that is not there yet, returning
/// those written. A file's folder need not be one of [`KINDS`].
fn write(home: &Path, files: &[(&str, &str)]) -> Result<Vec<String>, Error> {
    let mut wrote = Vec::new();
    for &(path, source) in files {
        let file = home.join(path);
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|error| Error::io("create", dir, error))?;
        }
        if create(&file, source)? {
            wrote.push(path.to_string());
        }
    }
    Ok(wrote)
}

/// Whether `home` is missing or empty, so [`ready`] fills it.
pub fn fresh(home: &Path) -> Result<bool, Error> {
    match fs::read_dir(home) {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(Error::io("read", home, error)),
    }
}

/// The files in `folder` a scene reaches through `daw.wave` and the like,
/// sorted: each `name.lua`, and each `name/` holding an `init.lua`, in
/// `home`, or among the stock files without one.
pub fn names(home: Option<&Path>, folder: &str) -> Vec<String> {
    let mut names: Vec<String> = match home {
        Some(home) => fs::read_dir(home.join(folder))
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| {
                        let path = entry.path();
                        let lua = path.extension().is_some_and(|ext| ext == "lua");
                        let stem = match (lua, path.join("init.lua").is_file()) {
                            (true, _) => path.file_stem(),
                            (false, true) => path.file_name(),
                            (false, false) => None,
                        }?;
                        stem.to_str().map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default(),
        None => STOCK
            .iter()
            .filter_map(|(path, _)| path.strip_prefix(folder)?.strip_prefix('/'))
            .filter_map(|file| file.strip_suffix(".lua"))
            .map(str::to_string)
            .collect(),
    };
    names.retain(|name| super::module_path(name).is_some_and(|path| path.iter().count() == 1));
    names.sort();
    names.dedup();
    names
}

/// The folder index: a class per folder and a field per file, typed by
/// the file itself through its `require`.
fn index(home: &Path) -> String {
    let mut out = String::from("\n-- the files of DAWESOME_HOME, by folder\n");
    for folder in FOLDERS {
        let class = format!("daw.{folder}");
        // a builder keeps its own class, which inherits its folder's files
        let builder = MODULES.iter().any(|(module, _)| *module == class);
        let table = match builder {
            true => format!("files_{folder}"),
            false => class.clone(),
        };
        match builder {
            true => out.push_str(&format!(
                "\n---@class daw.folder.{folder}\nlocal {table} = {{}}\n"
            )),
            false => out.push_str(&format!("\n---@class {class}\n{class} = {{}}\n")),
        }
        for name in names(Some(home), folder) {
            let identifier = name.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_')
                && !name.contains('-');
            let field = match identifier {
                true => format!(".{name}"),
                false => format!("[\"{name}\"]"),
            };
            out.push_str(&format!("{table}{field} = require(\"{folder}.{name}\")\n"));
        }
        if builder {
            out.push_str(&format!(
                "---@class {class}: daw.folder.{folder}\nlocal _{table}\n"
            ));
        }
    }
    out
}

/// Every indexed folder's files, to tell when the index would change.
pub type Listing = Vec<Vec<String>>;

/// The files of each of [`FOLDERS`] in `home`.
pub fn listing(home: &Path) -> Listing {
    FOLDERS
        .iter()
        .map(|folder| names(Some(home), folder))
        .collect()
}

/// Waits for a changed listing to settle before the index is rewritten,
/// so a save that renames and writes in quick steps is one rewrite.
pub struct Debounce {
    last: Listing,
    pending: Option<Listing>,
}

impl Debounce {
    pub fn new(last: Listing) -> Self {
        Self {
            last,
            pending: None,
        }
    }

    /// Takes the listing one poll saw. True once a change is seen twice
    /// running: the index should be rewritten.
    pub fn settled(&mut self, seen: Listing) -> bool {
        if seen == self.last {
            self.pending = None;
            return false;
        }
        if self.pending.as_ref() == Some(&seen) {
            self.last = seen;
            self.pending = None;
            return true;
        }
        self.pending = Some(seen);
        false
    }
}

/// Keeps `.meta.lua`'s index current while it lives, polling the folders
/// on a thread of its own; stopped and joined on drop.
pub struct Watch {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Watch {
    /// Polls `home` every `every`.
    pub fn start(home: std::path::PathBuf, every: std::time::Duration) -> Self {
        use std::sync::atomic::{AtomicBool, Ordering};
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let stopped = std::sync::Arc::clone(&stop);
        // taken now, so a file added before the thread runs is a change
        let mut debounce = Debounce::new(listing(&home));
        let thread = std::thread::Builder::new()
            .name("dawesome-index".to_string())
            .spawn(move || {
                // short naps, so a drop is not kept waiting a whole poll
                let nap = every.min(std::time::Duration::from_millis(50));
                let mut waited = std::time::Duration::ZERO;
                while !stopped.load(Ordering::Relaxed) {
                    std::thread::sleep(nap);
                    waited += nap;
                    if waited < every {
                        continue;
                    }
                    waited = std::time::Duration::ZERO;
                    if !debounce.settled(listing(&home)) {
                        continue;
                    }
                    match refresh(&home) {
                        Ok(_) => events::index_refreshed(&home),
                        Err(error) => events::index_not_refreshed(&format!("{error:#}")),
                    }
                }
            })
            .ok();
        Self { stop, thread }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The path `name` names: as given with an extension or as a dotfile,
/// else with `.lua` added, as `wave/triangle` is `wave/triangle.lua`.
fn candidate(name: &str) -> String {
    let name = name.replace('\\', "/");
    let file = Path::new(&name);
    let dotfile = file
        .file_name()
        .is_some_and(|file| file.to_string_lossy().starts_with('.'));
    match file.extension().is_some() || dotfile {
        true => name,
        false => format!("{name}.lua"),
    }
}

/// The stock path `name` names.
pub fn stock_path(name: &str) -> Option<&'static str> {
    let candidate = candidate(name);
    STOCK
        .iter()
        .map(|(path, _)| *path)
        .find(|path| *path == candidate)
}

/// The file `name` names in `home`, as `instrument/morph` is
/// `instrument/morph.lua`.
pub fn find(home: &Path, name: &Path) -> Result<PathBuf, Error> {
    let path = home.join(candidate(&name.to_string_lossy()));
    if path.is_file() {
        return Ok(path);
    }
    let looked = vec![path];
    let have = looked
        .first()
        .and_then(|path| path.parent())
        .filter(|folder| folder.is_dir())
        .map(super::scenes::names)
        .transpose()?;
    Err(super::ErrorKind::NoHomeFile {
        name: name.display().to_string(),
        looked,
        have,
        error: None,
    }
    .into())
}

/// Whether the stock file `path` is in `home` and differs from stock.
pub fn differs(home: &Path, path: &str) -> Result<bool, Error> {
    let file = home.join(path);
    match fs::read(&file) {
        Ok(bytes) => Ok(bytes != stock(path).unwrap_or_default().as_bytes()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(Error::io("read", &file, error)),
    }
}

/// The stock files `home` lacks: deleted, or new since the folder was
/// made. Nothing when there is no folder.
pub fn missing(home: &Path) -> Vec<&'static str> {
    if !home.is_dir() {
        return Vec::new();
    }
    STOCK
        .iter()
        .map(|(path, _)| *path)
        .filter(|path| home.join(path).symlink_metadata().is_err())
        .collect()
}

/// What restoring did, or would do, to one stock file.
#[derive(Debug, PartialEq)]
pub enum Restored {
    /// it was missing, and is written
    Written,
    /// it differed, and is replaced, the old one kept at [`backup`]
    Replaced,
    /// it differed, and is kept
    Kept,
}

/// Where restore keeps the file at `path` it replaces: beside it, as
/// `name.lua.bak`.
pub fn backup(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".bak");
    path.with_file_name(name)
}

/// Writes the stock version of `path` back into `home`: at once when it is
/// missing, and in place of the user's, kept at [`backup`], when `replace`
/// agrees. A file that matches stock is left out. Each file left as stock
/// is set in `record`. With `dry`, says what it would do and writes nothing.
pub fn restore(
    home: &Path,
    path: &'static str,
    record: &mut record::Record,
    dry: bool,
    replace: impl FnOnce() -> bool,
) -> Result<Option<Restored>, Error> {
    let source = stock(path).unwrap_or_default();
    let file = home.join(path);
    let restored = match fs::read(&file) {
        Ok(bytes) if bytes == source.as_bytes() => None,
        Ok(_) if replace() => Some(Restored::Replaced),
        Ok(_) => Some(Restored::Kept),
        Err(error) if error.kind() == ErrorKind::NotFound => Some(Restored::Written),
        Err(error) => return Err(Error::io("read", &file, error)),
    };
    if restored != Some(Restored::Kept) {
        record.set(path, source);
    }
    if dry {
        return Ok(restored);
    }
    if restored == Some(Restored::Replaced) {
        let bak = backup(&file);
        fs::copy(&file, &bak).map_err(|error| Error::io("write", &bak, error))?;
    }
    if matches!(restored, Some(Restored::Written | Restored::Replaced)) {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|error| Error::io("create", dir, error))?;
        }
        fs::write(&file, source).map_err(|error| Error::io("write", &file, error))?;
    }
    Ok(restored)
}

/// Writes `source` to `path` when nothing is there; whether it did.
fn create(path: &Path, source: &str) -> Result<bool, Error> {
    // create_new: a file of the user's, or a link, is never replaced
    let created = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path);
    let mut created = match created {
        Ok(created) => created,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(Error::io("create", path, error)),
    };
    created
        .write_all(source.as_bytes())
        .map_err(|error| Error::io("write", path, error))?;
    Ok(true)
}

/// The line that dates `.meta.lua` to the build that wrote it.
fn stamp() -> String {
    format!(
        "-- dawesome {}: rewritten by dawesome",
        crate::release::VERSION
    )
}

/// Rewrites `.meta.lua` when its content would change: another build
/// wrote it, or a folder's files changed. Whether it wrote.
pub fn refresh(home: &Path) -> Result<bool, Error> {
    let path = home.join(META);
    let index = index(home);
    let current = fs::read_to_string(&path).is_ok_and(|source| {
        source.lines().nth(1) == Some(stamp().as_str()) && source.ends_with(&index)
    });
    if current {
        return Ok(false);
    }
    let meta = format!("{}{index}", meta()?);
    fs::write(&path, meta).map_err(|error| Error::io("write", &path, error))?;
    Ok(true)
}

/// The editor types: each language module run in order as a local, so
/// the language server reads their annotations as one file, then the
/// settings' types. [`refresh`] adds the folder index.
pub(super) fn meta() -> Result<String, Error> {
    let mut out = format!("---@meta\n{}\n", stamp());
    for name in ordered() {
        let source = MODULES
            .iter()
            .find(|(module, _)| *module == name)
            .map_or("", |(_, source)| source);
        out.push_str(&format!(
            "\nlocal {} = (function()\n{}\nend)()\n",
            local(name),
            inlined(source)
        ));
    }
    out.push_str(&format!("\n---@type daw\ndaw = {}\n\n", local("daw")));
    out.push_str(&super::config::meta()?);
    Ok(out)
}

/// The local a module is held in: `daw.input.midi` is
/// `module_daw_input_midi`, apart from the global `daw`.
fn local(name: &str) -> String {
    format!("module_{}", name.replace('.', "_"))
}

/// Every `daw` module a source requires, in order.
fn required(source: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find("require(\"") {
        rest = &rest[at + "require(\"".len()..];
        let Some(end) = rest.find("\")") else { break };
        let name = &rest[..end];
        if name == "daw" || name.starts_with("daw.") {
            names.push(name);
        }
        rest = &rest[end..];
    }
    names
}

/// The embedded modules, each after the modules it requires.
fn ordered() -> Vec<&'static str> {
    fn visit(name: &'static str, out: &mut Vec<&'static str>) {
        if out.contains(&name) {
            return;
        }
        let Some((module, source)) = MODULES.iter().find(|(module, _)| *module == name) else {
            return;
        };
        for dep in required(source) {
            if let Some((dep, _)) = MODULES.iter().find(|(module, _)| *module == dep) {
                visit(dep, out);
            }
        }
        out.push(module);
    }
    let mut out = Vec::new();
    for (module, _) in MODULES {
        visit(module, &mut out);
    }
    out
}

/// `source` with each embedded module's `require` replaced by its local,
/// and each Rust-built one by a stand-in its annotations type.
fn inlined(source: &str) -> String {
    let mut out = source.to_string();
    for name in required(source) {
        let call = format!("require(\"{name}\")");
        let with = match MODULES.iter().any(|(module, _)| *module == name) {
            true => local(name),
            false if name == super::module::SITE => "function() return \"\" end".to_string(),
            false if name == super::module::STOCK => {
                "function(name) return require(name) end".to_string()
            }
            false => "{}".to_string(),
        };
        out = out.replace(&call, &with);
    }
    out
}

#[cfg(test)]
mod tests;
