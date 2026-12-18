//! What became of the home folder's files.

use std::path::Path;

use tracing::{debug, info, warn};

pub fn stock_written(file: &str) {
    info!(target: "home", file, "stock file written");
}

pub(crate) fn device_written(file: &str) {
    info!(target: "home", file, "device file written");
}

/// The session plays without a device file.
pub(crate) fn device_not_written(error: &str) {
    crate::diagnostic::report(&[crate::diagnostic::Diagnostic::from(
        crate::diagnostic::Cli::DeviceNotWritten {
            error: error.to_string(),
        },
    )]);
}

pub(crate) fn index_refreshed(home: &Path) {
    debug!(target: "home", home = %home.display(), "index refreshed");
}

pub(crate) fn index_not_refreshed(error: &str) {
    crate::diagnostic::report(&[crate::diagnostic::Diagnostic::from(
        crate::diagnostic::Cli::IndexNotRefreshed {
            error: error.to_string(),
        },
    )]);
}

/// A default needed `file`, which is gone, so the built-in copy stood in;
/// `restore` is the command that puts it back.
pub fn stock_missing(file: &str, why: &str, restore: &str) {
    warn!(
        name: crate::diagnostic::DRAWN,
        target: "home",
        file,
        why,
        restore,
        "stock file missing; using the built-in copy"
    );
}
