//! What a run of synth logs about itself.

use tracing::info;

use synth::release;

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

#[cfg(test)]
mod tests;
