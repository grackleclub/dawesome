//! What a run of synth logs about itself.

use tracing::info;

use synth::release;

/// A run of `command` began.
pub(super) fn started(command: &str) {
    info!(
        target: "run",
        version = release::VERSION,
        command,
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        "started"
    );
}

#[cfg(test)]
mod tests;
