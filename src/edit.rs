//! `synth edit`'s notices to the person running it.

use std::path::PathBuf;

use crate::log::{at, Log, CLI};

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// settings.lua is older than this version
    Outdated,
    /// no terminal to ask, so settings.lua is not rebuilt
    SettingsKept,
    /// no terminal to ask, so the stock file at `path` is not restored
    FileKept {
        path: String,
    },
    LuarcUnreadable {
        path: PathBuf,
        error: String,
    },
    /// the editor about to open, and which setting chose it
    Opening {
        editor: String,
        reason: &'static str,
    },
    /// a rebuild of `file` left out the options this version no longer has
    Dropped {
        file: String,
        paths: Vec<String>,
    },
}

impl Log for Event {
    fn level(&self) -> tracing::Level {
        match self {
            Self::Opening { .. } => tracing::Level::INFO,
            _ => tracing::Level::WARN,
        }
    }

    fn emit(&self) {
        let level = self.level();
        match self {
            Self::Outdated => at!(
                level,
                name: CLI,
                target: "edit",
                "{}",
                crate::view::report::OUTDATED
            ),
            Self::SettingsKept => at!(
                level,
                name: CLI,
                target: "edit",
                "not a terminal, so settings.lua is left as it is; pass --yes to rebuild it"
            ),
            Self::FileKept { path } => at!(
                level,
                name: CLI,
                target: "edit",
                path,
                "not a terminal, so the file is kept; pass --yes to replace it"
            ),
            Self::LuarcUnreadable { path, error } => at!(
                level,
                name: CLI,
                target: "edit",
                path = %path.display(),
                error,
                "cannot read .luarc.json"
            ),
            Self::Opening { editor, reason } => {
                at!(level, name: CLI, target: "edit", editor, reason, "opening")
            }
            Self::Dropped { file, paths } => at!(
                level,
                name: CLI,
                target: "edit",
                file,
                ?paths,
                "dropped options this version no longer has"
            ),
        }
    }
}

#[cfg(test)]
mod tests;
