//! What the inputs log: `input.keyboard`, `input.midi`, and `input.picker`.

use tracing::{debug, info};

use super::{midi, Source};
use crate::diagnostic::{Cli, Diagnostic};

pub(crate) fn note_on(source: &Source, instrument: &str, note: u8, velocity: u8) {
    match source {
        Source::Keyboard => {
            debug!(target: "input.keyboard", note, velocity, instrument, "note on");
        }
        Source::Midi(device) => {
            debug!(target: "input.midi", device, note, velocity, instrument, "note on");
        }
    }
}

pub(crate) fn note_off(source: &Source, instrument: &str, note: u8) {
    match source {
        Source::Keyboard => debug!(target: "input.keyboard", note, instrument, "note off"),
        Source::Midi(device) => {
            debug!(target: "input.midi", device, note, instrument, "note off");
        }
    }
}

pub(crate) fn picked(instrument: &str) {
    info!(target: "input.picker", instrument, "picked");
}

pub(crate) fn port_opened(port: &str) {
    info!(target: "input.midi", port, "port opened");
}

/// An open port is the narrative; a device left unplayed is probably not
/// what the scene meant, so it is a diagnostic.
pub(crate) fn status(status: &midi::Status) {
    match status {
        midi::Status::Open(device) => info!(target: "input.midi", device, "opened"),
        midi::Status::Ports(ports) => info!(target: "input.midi", ports, "opened"),
        _ => crate::diagnostic::report(&midi_status(status).into_iter().collect::<Vec<_>>()),
    }
}

/// `status` as a diagnostic, when it is one to act on.
pub(crate) fn midi_status(status: &midi::Status) -> Option<Diagnostic> {
    match status {
        midi::Status::NotFound(device) => Some(
            Diagnostic::from(Cli::MidiNotFound {
                device: device.clone(),
            })
            .with_help("dawesome doctor (lists MIDI ports)"),
        ),
        midi::Status::Failed(error) => Some(Diagnostic::from(Cli::MidiFailed {
            error: error.clone(),
        })),
        midi::Status::Open(_) | midi::Status::Ports(_) => None,
    }
}
