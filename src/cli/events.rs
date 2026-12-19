//! What a run of dawesome logs about itself.

use tracing::info;

use dawesome::release;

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

/// `dawesome check` finished with the scene at `path`, pass or fail, finding
/// `errors` and `warnings` in `took`.
pub(super) fn checked(
    path: &std::path::Path,
    errors: usize,
    warnings: usize,
    took: std::time::Duration,
) {
    info!(
        target: "check",
        path = %path.display(),
        errors,
        warnings,
        check_ms = took.as_micros() as f64 / 1000.0,
        "checked"
    );
}

#[cfg(test)]
mod tests;
