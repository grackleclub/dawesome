//! Inputs: keyboard, midi, audio.
//!
//! `keyboard` turns key presses into note events. A layout is Lua's,
//! checked into a `Keymap` by `script`; this module reads keys against it
//! and hands each `Event` back to the session, which pushes it into the
//! ring the audio callback reads.
//!
//! `midi` does the same for MIDI messages, on each device's own thread
//! and ring.
//!
//! [`audio`] is hardware device input.

pub mod audio;
pub(crate) mod keyboard;
pub mod midi;

pub use keyboard::Gating;

use crate::spec::Event;

/// Record a note `from` an input, naming its instrument by `labels`;
/// anything else is not recorded.
pub fn note(event: &Event, labels: &[String], from: &str) {
    let label = |at: usize| labels.get(at).map_or("", String::as_str);
    match *event {
        Event::NoteOn {
            instrument,
            note,
            velocity,
        } => tracing::debug!(
            note,
            velocity,
            instrument = label(instrument),
            from,
            "note on"
        ),
        Event::NoteOff { instrument, note } => {
            tracing::debug!(note, instrument = label(instrument), from, "note off")
        }
        _ => {}
    }
}
