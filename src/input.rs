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

/// Which input played a note.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Keyboard,
    /// the MIDI device, by name
    Midi(String),
}

/// Record a note `from` an input, naming its instrument by `labels`;
/// anything else is not recorded.
pub fn note(event: &Event, labels: &[String], from: &Source) {
    let label = |at: usize| labels.get(at).map_or("", String::as_str);
    // a callsite's target is fixed, so each input has its own
    match (*event, from) {
        (
            Event::NoteOn {
                instrument,
                note,
                velocity,
            },
            Source::Keyboard,
        ) => tracing::debug!(
            target: "input.keyboard",
            note,
            velocity,
            instrument = label(instrument),
            "note on"
        ),
        (
            Event::NoteOn {
                instrument,
                note,
                velocity,
            },
            Source::Midi(device),
        ) => tracing::debug!(
            target: "input.midi",
            device,
            note,
            velocity,
            instrument = label(instrument),
            "note on"
        ),
        (Event::NoteOff { instrument, note }, Source::Keyboard) => tracing::debug!(
            target: "input.keyboard",
            note,
            instrument = label(instrument),
            "note off"
        ),
        (Event::NoteOff { instrument, note }, Source::Midi(device)) => tracing::debug!(
            target: "input.midi",
            device,
            note,
            instrument = label(instrument),
            "note off"
        ),
        _ => {}
    }
}
