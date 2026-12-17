//! `synth update`'s notices to the person running it.

use tracing::warn;

use crate::log::CLI;

/// None found where `looked` says, so requests go unauthenticated.
pub(crate) fn no_token(looked: &str) {
    warn!(
        name: CLI,
        target: "update",
        looked,
        unauthenticated_per_hour = 60,
        "no GitHub token; unauthenticated requests are limited"
    );
}

pub(crate) fn token_rejected() {
    warn!(
        name: CLI,
        target: "update",
        "GitHub rejected the token; retrying unauthenticated"
    );
}

/// The new binary's `edit --sync` exited with `status`.
pub fn sync_failed(status: &str) {
    warn!(name: CLI, target: "update", status, "synth edit --sync failed; run it again");
}

pub fn sync_not_run(error: &str) {
    warn!(name: CLI, target: "update", error, "could not run synth edit --sync");
}
