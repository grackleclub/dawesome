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

use std::sync::Arc;

use crate::log::Log;
use crate::spec;

/// Which input played a note.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Keyboard,
    /// the MIDI device, by name
    Midi(Arc<str>),
}

/// What an input did.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Event {
    NoteOn {
        source: Source,
        /// the instrument's label, when the scene gave it one
        instrument: Option<Arc<str>>,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        source: Source,
        instrument: Option<Arc<str>>,
        note: u8,
    },
    /// a MIDI port opened, by its name
    PortOpened { port: String },
    /// what became of a scene's MIDI device
    Midi(midi::Status),
}

impl Log for Event {
    fn level(&self) -> tracing::Level {
        match self {
            Self::NoteOn { .. } | Self::NoteOff { .. } => tracing::Level::DEBUG,
            Self::PortOpened { .. }
            | Self::Midi(midi::Status::Open(_) | midi::Status::Ports(_)) => tracing::Level::INFO,
            Self::Midi(midi::Status::NotFound(_) | midi::Status::Failed(_)) => tracing::Level::WARN,
        }
    }

    fn emit(&self) {
        use crate::log::at;
        let level = self.level();
        // a callsite's target is fixed, so each input has its own
        match self {
            Self::NoteOn {
                source: Source::Keyboard,
                instrument,
                note,
                velocity,
            } => at!(
                level,
                target: "input.keyboard",
                note,
                velocity,
                instrument = instrument.as_deref().unwrap_or_default(),
                "note on"
            ),
            Self::NoteOn {
                source: Source::Midi(device),
                instrument,
                note,
                velocity,
            } => at!(
                level,
                target: "input.midi",
                device = &**device,
                note,
                velocity,
                instrument = instrument.as_deref().unwrap_or_default(),
                "note on"
            ),
            Self::NoteOff {
                source: Source::Keyboard,
                instrument,
                note,
            } => at!(
                level,
                target: "input.keyboard",
                note,
                instrument = instrument.as_deref().unwrap_or_default(),
                "note off"
            ),
            Self::NoteOff {
                source: Source::Midi(device),
                instrument,
                note,
            } => at!(
                level,
                target: "input.midi",
                device = &**device,
                note,
                instrument = instrument.as_deref().unwrap_or_default(),
                "note off"
            ),
            Self::PortOpened { port } => at!(level, target: "input.midi", port, "port opened"),
            Self::Midi(midi::Status::Open(device)) => {
                at!(level, target: "input.midi", device, "opened")
            }
            Self::Midi(midi::Status::Ports(ports)) => {
                at!(level, target: "input.midi", ports, "opened")
            }
            Self::Midi(midi::Status::NotFound(device)) => {
                at!(level, target: "input.midi", device, "not found")
            }
            Self::Midi(midi::Status::Failed(error)) => {
                at!(level, target: "input.midi", error, "failed")
            }
        }
    }
}

/// A note `from` an input, naming its instrument by `labels`; anything
/// else is none.
pub(crate) fn note(event: &spec::Event, labels: &[Arc<str>], from: &Source) -> Option<Event> {
    let label = |at: usize| labels.get(at).cloned();
    match *event {
        spec::Event::NoteOn {
            instrument,
            note,
            velocity,
        } => Some(Event::NoteOn {
            source: from.clone(),
            instrument: label(instrument),
            note,
            velocity,
        }),
        spec::Event::NoteOff { instrument, note } => Some(Event::NoteOff {
            source: from.clone(),
            instrument: label(instrument),
            note,
        }),
        _ => None,
    }
}
