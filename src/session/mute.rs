//! What is muted, shared with the threads that act on it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::spec::Event;

/// Each instrument's mute, read by every input's ring, and the output's,
/// read by the audio callback once per buffer. The model sets them.
#[derive(Clone, Debug)]
pub(crate) struct Mutes {
    voices: Arc<[AtomicBool]>,
    out: Arc<AtomicBool>,
}

impl Mutes {
    /// `instruments` voices and the output, none muted.
    pub(crate) fn new(instruments: usize) -> Self {
        Self {
            voices: (0..instruments).map(|_| AtomicBool::new(false)).collect(),
            out: Arc::new(AtomicBool::new(false)),
        }
    }

    /// The output's flag, for the callback.
    pub(crate) fn out(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.out)
    }

    pub(crate) fn set_voice(&self, instrument: usize, muted: bool) {
        if let Some(flag) = self.voices.get(instrument) {
            flag.store(muted, Ordering::Relaxed);
        }
    }

    pub(crate) fn set_out(&self, muted: bool) {
        self.out.store(muted, Ordering::Relaxed);
    }

    /// Whether `event` reaches the player: a muted instrument's note on
    /// does not, and everything else does, so no note is left held.
    pub(crate) fn passes(&self, event: &Event) -> bool {
        match *event {
            Event::NoteOn { instrument, .. } => !self
                .voices
                .get(instrument)
                .is_some_and(|flag| flag.load(Ordering::Relaxed)),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests;
