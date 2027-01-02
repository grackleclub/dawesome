//! Catches SIGXCPU, which the kernel sends when a realtime thread passes
//! its soft CPU limit, and drops that thread to normal priority before the
//! hard limit kills the process.

use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use signal_hook::consts::SIGXCPU;
use signal_hook::iterator::{Handle, Signals};

use super::{runaway, Shared};

/// Owns the watcher thread; dropping it stops the watcher.
pub(super) struct Watcher {
    signals: Handle,
    thread: Option<JoinHandle<()>>,
}

impl Watcher {
    pub(super) fn spawn(shared: Arc<Shared>) -> io::Result<Self> {
        let mut signals = Signals::new([SIGXCPU])?;
        let handle = signals.handle();
        let thread = thread::Builder::new()
            .name("realtime-watch".into())
            .spawn(move || {
                for _ in signals.forever() {
                    runaway(&shared);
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
