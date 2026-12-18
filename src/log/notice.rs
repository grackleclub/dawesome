//! Notices from `doctor`, `check`, and `play` to the person running them.

use std::time::Duration;

use tracing::info;

use crate::diagnostic::{report, Cli, Diagnostic};

/// What about the environment will sound or play wrong, reported once.
pub fn doctor_warnings<S: AsRef<str>>(warnings: &[S]) {
    let found: Vec<Diagnostic> = warnings
        .iter()
        .map(|warning| {
            Diagnostic::from(Cli::DoctorWarning {
                warning: warning.as_ref().to_string(),
            })
        })
        .collect();
    report(&found);
}

/// settings.lua is older than this version, and lacks the options added
/// since.
pub fn outdated(lacking: &crate::script::Lacking) -> Diagnostic {
    let missing = Cli::Outdated {
        missing: lacking.options.len(),
        since: lacking.since.clone(),
    };
    let help = format!("{} (adds them; keeps your values)", crate::script::SYNC);
    Diagnostic::from(missing).with_help(help)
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
