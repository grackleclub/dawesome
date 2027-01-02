//! No request is made here: macOS runs the callback on CoreAudio's own
//! realtime thread, and Windows promotes through cpal.

use super::{Outcome, Readiness, Request, Target};

pub(super) fn readiness(_priority: u32) -> Readiness {
    Readiness::NotNeeded
}

pub(super) fn current() -> Option<Target> {
    None
}

pub(super) fn promote(_target: Target, _request: &Request) -> Outcome {
    Outcome::Unsupported
}

pub(super) fn demote(_target: Target) -> Result<(), String> {
    Ok(())
}
