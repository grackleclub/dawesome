//! Catches SIGXCPU, which the kernel sends when a realtime thread passes
//! its soft CPU limit, and drops that thread to normal priority before the
//! hard limit kills the process.

use std::io;
use std::sync::{Arc, PoisonError};
use std::thread::{self, JoinHandle};

use signal_hook::consts::SIGXCPU;
use signal_hook::iterator::{Handle, Signals};

use super::{events, Demote, Shared};
use crate::audio::device::{Realtime, Stats};

/// Owns the watcher thread; dropping it stops the watcher.
pub(super) struct Watcher {
    signals: Handle,
    thread: Option<JoinHandle<()>>,
}

impl Watcher {
    pub(super) fn spawn(
        shared: Arc<Shared>,
        stats: Arc<Stats>,
        demote: Box<Demote>,
    ) -> io::Result<Self> {
        let mut signals = Signals::new([SIGXCPU])?;
        let handle = signals.handle();
        let thread = thread::Builder::new()
            .name("realtime-watch".into())
            .spawn(move || {
                for _ in signals.forever() {
                    demote_promoted(&shared, &stats, &demote);
                }
            })?;
        Ok(Self {
            signals: handle,
            thread: Some(thread),
        })
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.signals.close();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn demote_promoted(shared: &Shared, stats: &Stats, demote: &Demote) {
    let promoted = shared
        .promoted
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    let Some(target) = promoted else {
        return;
    };
    match demote(target) {
        Ok(()) => {
            stats.record_realtime(Realtime::Demoted);
            events::demoted(target.tid);
        }
        Err(error) => events::not_demoted(target.tid, &error),
    }
}
