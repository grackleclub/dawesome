//! `synth uninstall`'s notices to the person running it.

use std::path::Path;

use tracing::warn;

use crate::log::CLI;

/// The PATH line install added stays, for this reason.
pub(crate) fn path_not_restored(why: &str) {
    warn!(name: CLI, target: "install", why, "path not restored");
}

pub(crate) fn not_removed(folder: &Path, error: &str) {
    warn!(name: CLI, target: "install", folder = %folder.display(), error, "not removed");
}

pub fn folders_kept() {
    warn!(
        name: CLI,
        target: "install",
        "not a terminal, so nothing is removed; pass --yes to remove synth's folders"
    );
}
