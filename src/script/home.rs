//! The home folder, `SYNTH_HOME`: settings.lua and every module a scene
//! requires. Stock files are written once, when synth creates the
//! folder; nothing is written into it later unasked, so a file the user
//! deletes stays deleted. Without a home folder, the stock files are read
//! from the binary.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use super::{Error, MODULES};
use crate::log::{emit, Log};

/// What became of the home folder's files.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    StockWritten {
        file: String,
    },
    DeviceWritten {
        file: String,
    },
    /// the session plays without a device file
    DeviceNotWritten {
        error: String,
    },
    IndexRefreshed {
        home: PathBuf,
    },
    IndexNotRefreshed {
        error: String,
    },
    /// a default needed `file`, which is gone, so the built-in copy stood in
    StockMissing {
        file: String,
        why: String,
        /// the command that puts it back
        restore: String,
    },
}

impl Log for Event {
    fn level(&self) -> tracing::Level {
        match self {
            Self::StockWritten { .. } | Self::DeviceWritten { .. } => tracing::Level::INFO,
            Self::IndexRefreshed { .. } => tracing::Level::DEBUG,
            Self::DeviceNotWritten { .. }
            | Self::IndexNotRefreshed { .. }
            | Self::StockMissing { .. } => tracing::Level::WARN,
        }
    }

    fn emit(&self) {
        use crate::log::at;
        let level = self.level();
        match self {
            Self::StockWritten { file } => at!(level, target: "home", file, "stock file written"),
            Self::DeviceWritten { file } => {
                at!(level, target: "home", file, "device file written")
            }
            Self::DeviceNotWritten { error } => {
                at!(level, target: "home", error, "no device file written")
            }
            Self::IndexRefreshed { home } => {
                at!(level, target: "home", home = %home.display(), "index refreshed")
            }
            Self::IndexNotRefreshed { error } => {
                at!(level, target: "home", error, "index not refreshed")
            }
            Self::StockMissing { file, why, restore } => at!(
                level,
                target: "home",
                file,
                why,
                restore,
                "stock file missing; using the built-in copy"
            ),
        }
    }
}

/// The folder per kind of module, created in every home folder.
pub const KINDS: [&str; 9] = [
    "scenes",
    "instruments",
    "keyboards",
    "waves",
    "slopes",
    "tunings",
    "patterns",
    "effects",
    "devices",
];

/// The value a folder's files are read through: `waves` is `synth.wave`.
pub fn value(folder: &str) -> &str {
    folder.strip_suffix('s').unwrap_or(folder)
}

/// The folders whose files are values, as `synth.wave.sine` is
/// `waves/sine.lua`. Scenes are played, never indexed.
pub const FOLDERS: [&str; 8] = [
    "instruments",
    "keyboards",
    "waves",
    "slopes",
    "tunings",
    "patterns",
    "effects",
    "devices",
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
                        // written by `synth edit`, merged with the user's own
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
/// or is empty, is created with a folder per kind and every stock file;
/// an existing one gets nothing but a current `.meta.lua`. Returns the
/// stock files it wrote.
pub fn ready(home: &Path) -> Result<Vec<String>, Error> {
    let new = match fs::read_dir(home) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) if error.kind() == ErrorKind::NotFound => true,
        Err(error) => return Err(Error::io("read", home, error)),
    };
    let mut wrote = Vec::new();
    if new {
        for kind in KINDS {
            let dir = home.join(kind);
            fs::create_dir_all(&dir).map_err(|error| Error::io("create", &dir, error))?;
        }
        for &(path, source) in STOCK.iter() {
            if create(&home.join(path), source)? {
                wrote.push(path.to_string());
            }
        }
    }
    refresh(home)?;
    Ok(wrote)
}

/// The files in `folder` a scene reaches through `synth.wave` and the like,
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
    let mut out = String::from("\n-- the files of SYNTH_HOME, by folder\n");
    for folder in FOLDERS {
        let value = value(folder);
        let class = format!("synth.{value}");
        // a builder keeps its own class, which inherits its folder's files
        let builder = MODULES.iter().any(|(module, _)| *module == class);
        let table = match builder {
            true => format!("files_{folder}"),
            false => class.clone(),
        };
        match builder {
            true => out.push_str(&format!(
                "\n---@class synth.folder.{folder}\nlocal {table} = {{}}\n"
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
                "---@class {class}: synth.folder.{folder}\nlocal _{table}\n"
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
            .name("synth-index".to_string())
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
                        Ok(_) => emit(Event::IndexRefreshed { home: home.clone() }),
                        Err(error) => emit(Event::IndexNotRefreshed {
                            error: format!("{error:#}"),
                        }),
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

/// The stock path `name` names: as given, or with `.lua` added, as
/// `waves/triangle` is `waves/triangle.lua`.
pub fn stock_path(name: &str) -> Option<&'static str> {
    let name = name.replace('\\', "/");
    STOCK
        .iter()
        .map(|(path, _)| *path)
        .find(|path| *path == name || path.strip_suffix(".lua") == Some(name.as_str()))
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

/// What restoring did to one stock file.
#[derive(Debug, PartialEq)]
pub enum Restored {
    /// it was missing, and is written
    Written,
    /// it differed, and is replaced
    Replaced,
    /// it differed, and is kept
    Kept,
}

/// Writes the stock version of `path` back into `home`: at once when it is
/// missing, and in place of the user's when `replace` agrees. A file that
/// matches stock is left out.
pub fn restore(
    home: &Path,
    path: &'static str,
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
    format!("-- synth {}: rewritten by synth", crate::release::VERSION)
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
    out.push_str(&format!("\n---@type synth\nsynth = {}\n\n", local("synth")));
    out.push_str(&super::config::meta()?);
    Ok(out)
}

/// The local a module is held in: `synth.input.midi` is
/// `module_synth_input_midi`, apart from the global `synth`.
fn local(name: &str) -> String {
    format!("module_{}", name.replace('.', "_"))
}

/// Every `synth` module a source requires, in order.
fn required(source: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find("require(\"") {
        rest = &rest[at + "require(\"".len()..];
        let Some(end) = rest.find("\")") else { break };
        let name = &rest[..end];
        if name == "synth" || name.starts_with("synth.") {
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
