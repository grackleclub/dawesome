//! Notices from `doctor`, `check`, and `play` to the person running them.

use std::time::Duration;

use tracing::{info, warn};

use super::CLI;

/// Something about the environment that will sound or play wrong.
pub fn doctor_warning(warning: &str) {
    warn!(name: CLI, target: "doctor", "{warning}");
}

/// settings.lua is older than this version.
pub fn check_outdated() {
    warn!(name: CLI, target: "check", "{}", crate::view::report::OUTDATED);
}

/// `events` notes start playing, for `length`.
pub fn playing(events: usize, length: Duration) {
    info!(
        target: "play",
        events,
        length_ms = length.as_micros() as f64 / 1000.0,
        "playing"
    );
}
