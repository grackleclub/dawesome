//! Mute flags shared with the input and audio threads.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::spec::Event;

/// Voice and output mutes: the model writes them, the rings and the
/// callback read them.
#[derive(Clone, Debug)]
pub(crate) struct Mutes {
    voices: Arc<[AtomicBool]>,
    out: Arc<AtomicBool>,
}

impl Mutes {
    /// None muted.
    pub(crate) fn new(instruments: usize) -> Self {
        Self {
            voices: (0..instruments).map(|_| AtomicBool::new(false)).collect(),
            out: Arc::new(AtomicBool::new(false)),
        }
    }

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

    /// Drops only a muted voice's note on, so no note is left held.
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
