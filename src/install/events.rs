//! `dawesome uninstall`'s notices to the person running it.

use std::path::Path;

use crate::diagnostic::{report, Cli, Diagnostic};

/// The PATH line install added stays, for this reason.
pub(crate) fn path_not_restored(why: &str) {
    report(&[Diagnostic::from(Cli::PathNotRestored {
        why: why.to_string(),
    })]);
}

pub(crate) fn not_removed(folder: &Path, error: &str) {
    report(&[Diagnostic::from(Cli::NotRemoved {
        folder: folder.display().to_string(),
        error: error.to_string(),
    })]);
}

pub fn folders_kept() {
    report(&[Diagnostic::from(Cli::FoldersKept).with_help("dawesome uninstall --purge --yes")]);
}
