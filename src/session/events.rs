//! What the session logs.

use tracing::warn;

pub(crate) fn mic_stays_muted() {
    warn!(target: "input.audio", muted = true, "mute already enabled, remaining muted");
    warn!(target: "input.audio", routed = false, "mic input routing not yet implemented");
}
