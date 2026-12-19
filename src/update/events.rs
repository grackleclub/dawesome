//! `dawesome update`'s notices to the person running it.

use tracing::debug;

use crate::diagnostic::{report, Cli, Diagnostic};

const SYNC: &str = "dawesome edit --sync";

/// None found where `looked` says, so requests go unauthenticated.
pub(crate) fn no_token(looked: &str) {
    report(&[Diagnostic::from(Cli::NoToken {
        looked: looked.to_string(),
        per_hour: 60,
    })]);
}

pub(crate) fn token_rejected() {
    report(&[Diagnostic::from(Cli::TokenRejected)]);
}

/// The new binary's `edit --sync` exited with `status`.
pub fn sync_failed(status: &str) {
    report(&[Diagnostic::from(Cli::SyncFailed {
        status: status.to_string(),
    })
    .with_help(SYNC)]);
}

pub fn sync_not_run(error: &str) {
    report(&[Diagnostic::from(Cli::SyncNotRun {
        error: error.to_string(),
    })
    .with_help(SYNC)]);
}

/// What the new binary's `edit --sync` printed.
pub fn synced(output: &str) {
    debug!(target: "update", output, "dawesome edit --sync");
}
