//! `synth edit`'s notices to the person running it.

use std::path::Path;

use tracing::info;

use crate::diagnostic::{report, Cli, Diagnostic};

/// settings.lua is older than this version.
pub fn outdated() {
    report(&[Diagnostic::from(Cli::Outdated).with_help("synth edit settings")]);
}

/// No terminal to ask, so settings.lua is not rebuilt.
pub fn settings_kept() {
    report(&[Diagnostic::from(Cli::SettingsKept).with_help("synth edit settings --yes")]);
}

/// No terminal to ask, so the stock files at `paths` are not restored.
pub fn files_kept(paths: &[&str]) {
    let all = match paths {
        [path] => format!("{} --yes", crate::script::restore(path)),
        _ => "synth edit --restore --yes".to_string(),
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

/// A rebuild of `file` left out the options this version no longer has.
pub fn dropped(file: &str, paths: &[String]) {
    info!(
        target: "edit",
        file,
        paths = %paths.join(", "),
        "dropped options this version no longer has"
    );
}
