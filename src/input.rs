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
pub(crate) mod events;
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

/// Log a note `from` an input, naming its instrument by `labels`;
/// anything else is not logged.
pub fn note(event: &Event, labels: &[String], from: &Source) {
    let label = |at: usize| labels.get(at).map_or("", String::as_str);
    match *event {
        Event::NoteOn {
            instrument,
            note,
            velocity,
            ..
        } => events::note_on(from, label(instrument), note, velocity),
        Event::NoteOff { instrument, note } => events::note_off(from, label(instrument), note),
        _ => {}
    }
}
