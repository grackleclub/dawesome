//! What the session logs.

use tracing::{info, warn};

pub(crate) fn unmuted(voice: &str) {
    info!(target: "instrument", voice, "unmuted");
}

pub(crate) fn input_audio_stays_muted() {
    warn!(target: "input.audio", muted = true, "mute already enabled, remaining muted");
    warn!(target: "input.audio", routed = false, "input.audio routing not yet implemented");
}

pub(crate) fn playing_muted(voice: &str) {
    warn!(
        target: "instrument",
        voice,
        muted = true,
        "muted instrument will not sound; fix: unmute, tui.unmute_auto=true, or tui.unmute_warn=false"
    );
}
