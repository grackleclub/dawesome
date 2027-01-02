//! One stream's realtime record, which its callback, its helper and the
//! SIGXCPU watcher share.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};

use super::Realtime;
use crate::audio::realtime::HEAVY_LOAD;

#[derive(Default)]
pub(crate) struct Promotion {
    /// the latest request's [`Realtime`]
    state: AtomicU8,
    /// demotions past the realtime CPU limit this run; never reset by a
    /// snapshot
    demotions: AtomicU64,
    /// a callback reached [`HEAVY_LOAD`] since the helper last looked
    heavy: AtomicBool,
}

impl Promotion {
    pub(crate) fn record(&self, realtime: Realtime) {
        self.state.store(realtime as u8, Ordering::Relaxed);
    }

    pub(crate) fn realtime(&self) -> Realtime {
        match self.state.load(Ordering::Relaxed) {
            x if x == Realtime::Promoted as u8 => Realtime::Promoted,
            x if x == Realtime::Refused as u8 => Realtime::Refused,
            x if x == Realtime::Demoted as u8 => Realtime::Demoted,
            _ => Realtime::Unasked,
        }
    }

    /// Notes a callback's load; never blocks or allocates.
    pub(crate) fn load(&self, load: f32) {
        if load >= HEAVY_LOAD {
            self.heavy.store(true, Ordering::Relaxed);
        }
    }

    /// Whether a callback reached [`HEAVY_LOAD`] since the last take.
    pub(crate) fn take_heavy(&self) -> bool {
        self.heavy.swap(false, Ordering::Relaxed)
    }

    /// Counts one demotion, returning the run's total.
    pub(crate) fn record_demotion(&self) -> u64 {
        self.demotions.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub(crate) fn demotions(&self) -> u64 {
        self.demotions.load(Ordering::Relaxed)
    }
}
