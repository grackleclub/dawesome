//! `dawesome log --show`: show the report in the OS file manager.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};

/// `--show` has no file to show when the log goes to stdout.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("--show needs a file: drop --out - or --follow")]
pub(super) struct NoFile;

/// Whether `--show` can be honoured: only a report written to a file.
pub(super) fn check(show: bool, target: Option<&Path>) -> Result<(), NoFile> {
    match (show, target) {
        (true, None) => Err(NoFile),
        _ => Ok(()),
    }
}

/// The program and arguments that show `file` on `os`: macOS and Windows
/// select it, elsewhere its folder opens.
pub(super) fn show_command(os: &str, file: &Path) -> (&'static str, Vec<OsString>) {
    match os {
        "macos" => ("open", vec!["-R".into(), file.into()]),
        "windows" => {
            let mut select = OsString::from("/select,");
            select.push(file);
            ("explorer", vec![select])
        }
        _ => {
            let folder = file.parent().unwrap_or(file);
            ("xdg-open", vec![folder.into()])
        }
    }
}

/// Starts the file manager on `file` without waiting for it.
pub(super) fn show(file: &Path) -> Result<&'static str, (&'static str, std::io::Error)> {
    let file = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
    let (program, args) = show_command(std::env::consts::OS, &file);
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| program)
        .map_err(|e| (program, e))
}

#[cfg(test)]
mod tests;
