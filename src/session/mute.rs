//! Mute flags shared with the audio thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Voice and output mutes: the model writes them, the callback reads them.
#[derive(Clone, Debug)]
pub(crate) struct Mutes {
    voices: Arc<[Arc<AtomicBool>]>,
    out: Arc<AtomicBool>,
}

impl Mutes {
    /// None muted.
    pub(crate) fn new(instruments: usize) -> Self {
        Self {
            voices: (0..instruments).map(|_| Arc::default()).collect(),
            out: Arc::default(),
        }
    }

    pub(crate) fn out(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.out)
    }

    /// In instrument order.
    pub(crate) fn voices(&self) -> Vec<Arc<AtomicBool>> {
        self.voices.iter().map(Arc::clone).collect()
    }

    pub(crate) fn set_voice(&self, instrument: usize, muted: bool) {
        if let Some(flag) = self.voices.get(instrument) {
            flag.store(muted, Ordering::Relaxed);
        }
    }

    pub(crate) fn set_out(&self, muted: bool) {
        self.out.store(muted, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests;
