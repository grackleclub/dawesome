//! Notices from `doctor`, `check`, and `play` to the person running them.

use std::time::Duration;

use tracing::info;

use crate::diagnostic::{report, Cli, Diagnostic};

/// Something about the environment that will sound or play wrong.
pub fn doctor_warning(warning: &str) {
    report(&[Diagnostic::from(Cli::DoctorWarning {
        warning: warning.to_string(),
    })]);
}

/// settings.lua is older than this version.
pub fn check_outdated() {
    report(&[Diagnostic::from(Cli::Outdated).with_help("synth edit settings")]);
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
