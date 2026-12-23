//! What a run of dawesome logs about itself.

use std::path::Path;

use tracing::{debug, info, warn};

use dawesome::release;
use dawesome::spec::Setting;

/// [`started`]'s target.
pub(super) const TARGET: &str = "run";

/// A run of `command` began.
pub(super) fn started(command: &str) {
    info!(
        target: TARGET,
        version = release::VERSION,
        command,
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        "started"
    );
}

/// Every option this run took from `settings.lua` over the built-in
/// defaults, one event each, its value keeping the option's type.
pub(super) fn settings(settings: &[(String, Setting)]) {
    for (path, value) in settings {
        let path = path.as_str();
        match value {
            Setting::Integer(value) => debug!(target: TARGET, path, value, "setting"),
            Setting::Number(value) => debug!(target: TARGET, path, value, "setting"),
            Setting::Boolean(value) => debug!(target: TARGET, path, value, "setting"),
            Setting::Text(value) => {
                debug!(target: TARGET, path, value = value.as_str(), "setting");
            }
        }
    }
}

/// The home folder and the scene as given on the command line, which are
/// no `settings.lua` paths.
pub(super) fn paths(home: Option<&Path>, scene: Option<&Path>) {
    debug!(
        target: TARGET,
        home = home.map(|home| home.display().to_string()),
        scene = scene.map(|scene| scene.display().to_string()),
        "paths"
    );
}

/// `dawesome check` finished with the scene at `path`, pass or fail, finding
/// `errors` and `warnings` in `took`.
pub(super) fn checked(path: &Path, errors: usize, warnings: usize, took: std::time::Duration) {
    info!(
        target: "check",
        path = %path.display(),
        errors,
        warnings,
        check_ms = took.as_micros() as f64 / 1000.0,
        "checked"
    );
}

/// `dawesome log --show` could not start `program`.
pub(super) fn show_failed(program: &str, error: &std::io::Error) {
    warn!(target: "log", program, error = %error, "show failed");
}

#[cfg(test)]
mod tests;
