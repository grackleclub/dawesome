//! `synth edit`'s notices to the person running it.

use std::path::Path;

use tracing::{info, warn};

use crate::log::CLI;

/// settings.lua is older than this version.
pub fn outdated() {
    warn!(name: CLI, target: "edit", "{}", crate::view::report::OUTDATED);
}

/// No terminal to ask, so settings.lua is not rebuilt.
pub fn settings_kept() {
    warn!(
        name: CLI,
        target: "edit",
        "not a terminal, so settings.lua is left as it is; pass --yes to rebuild it"
    );
}

/// No terminal to ask, so the stock file at `path` is not restored.
pub fn file_kept(path: &str) {
    warn!(
        name: CLI,
        target: "edit",
        path,
        "not a terminal, so the file is kept; pass --yes to replace it"
    );
}

pub fn luarc_unreadable(path: &Path, error: &str) {
    warn!(name: CLI, target: "edit", path = %path.display(), error, "cannot read .luarc.json");
}

/// The editor about to open, and which setting chose it.
pub fn opening(editor: &str, reason: &str) {
    info!(name: CLI, target: "edit", editor, reason, "opening");
}

/// A rebuild of `file` left out the options this version no longer has.
pub fn dropped(file: &str, paths: &[String]) {
    warn!(
        name: CLI,
        target: "edit",
        file,
        ?paths,
        "dropped options this version no longer has"
    );
}
