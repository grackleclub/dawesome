//! What the session logs.

use tracing::{info, warn};

pub(crate) fn unmuted(voice: &str) {
    info!(target: "instrument", voice, "unmuted");
}

pub(crate) fn playing_muted(voice: &str) {
    warn!(
        target: "instrument",
        voice,
        muted = true,
        "muted instrument will not sound; fix: unmute, tui.unmute_auto=true, or tui.unmute_warn=false"
    );
}
