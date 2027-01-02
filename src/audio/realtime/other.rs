//! No request is made here: macOS runs the callback on CoreAudio's own
//! realtime thread, and Windows promotes through cpal.

use super::{Outcome, Request, Target};

pub(super) fn current() -> Option<Target> {
    None
}

pub(super) fn promote(_target: Target, _request: &Request) -> Outcome {
    Outcome::Unsupported
}
