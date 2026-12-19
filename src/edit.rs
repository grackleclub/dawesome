//! `dawesome edit`'s notices to the person running it.

use std::path::Path;

use tracing::info;

use crate::diagnostic::{report, Cli, Diagnostic};

/// No terminal to ask, so the stock files at `paths` are not restored.
pub fn files_kept(paths: &[&str]) {
    let all = match paths {
        [path] => format!("{} --yes", crate::script::restore(path)),
        _ => "dawesome edit --restore --yes".to_string(),
    };
    let kept: Vec<Diagnostic> = paths
        .iter()
        .map(|path| {
            Diagnostic::from(Cli::FileKept {
                path: path.to_string(),
            })
            .with_item(*path)
            .with_help(all.clone())
        })
        .collect();
    report(&kept);
}

pub fn luarc_unreadable(path: &Path, error: &str) {
    report(&[Diagnostic::from(Cli::LuarcUnreadable {
        path: path.display().to_string(),
        error: error.to_string(),
    })]);
}

/// The editor about to open, and which setting chose it.
pub fn opening(editor: &str, reason: &str) {
    info!(target: "edit", editor, reason, "opening");
}
