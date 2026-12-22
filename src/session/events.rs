//! What the session logs.

use tracing::warn;

/// The audio input is not mixed in, so its mute only draws.
pub(crate) fn mute_unimplemented(muted: bool) {
    match muted {
        true => warn!(target: "input.audio", muted, "mute not implemented"),
        false => warn!(target: "input.audio", muted, "unmute not implemented"),
    }
}
